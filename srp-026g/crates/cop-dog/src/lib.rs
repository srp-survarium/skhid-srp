//! Pure `no_std` blind-dog animation evaluator and skinning/hitbox pose
//! builder for Survarium 0.26g Path A ("dog in a bot slot").
//!
//! Maps Call of Pripyat's 33-bone blind-dog skeleton onto 33 unique slots of
//! 0.26g's 69-bone `scavengers_01.skeleton`. Given a deterministic simulation
//! state and time, it evaluates the baked CoP `.omf` keyframes and produces:
//! - the 33 model-space dog bone transforms (for hitboxes / diagnostics), and
//! - the 33 compensated skinning matrices
//!   `M_sent[d] = HUMAN_BIND[d] * DOG_BIND_INV[d] * M_dog[d]`
//!   (row-vector convention) so 0.26g's GPU skinning cancels the human bind
//!   pose exactly and deforms the dog mesh with zero distortion.

#![no_std]
#![forbid(unsafe_code)]

pub mod ai;

#[cfg(cop_dog_env_data)]
pub mod data {
    include!(env!("SRP_COP_DOG_DATA"));
}

#[cfg(not(cop_dog_env_data))]
pub mod data;

pub use data::{BakedClip, BoneKey, DOG_BONE_COUNT, DOG_PARENTS, DOG_TO_HUMAN};

/// Dedicated item dict_id for `dog_blind_body` (must match `cop_dog_026::DOG_SUIT_DICT_ID`).
pub const DOG_SUIT_DICT_ID: u32 = 1950;

/// Total bones in 0.26g's `scavengers_01.skeleton`.
pub const HUMAN_BONE_COUNT: usize = 69;

/// Exact 0.26g `scavengers_01.skeleton` bone name for each of the 33 CoP dog bones.
pub const DOG_HUMAN_BONE_NAMES: [&str; DOG_BONE_COUNT] = [
    "Hip",
    "LeftUpLeg",
    "LeftKnee",
    "LeftLeg",
    "LeftFoot",
    "LeftToe",
    "RightUpLeg",
    "RightKnee",
    "RightLeg",
    "RightFoot",
    "RightToe",
    "Spin",
    "Spin_1",
    "Chest",
    "Neck",
    "Head",
    "Jaw",
    "LeftClavicle",
    "LeftArm",
    "LeftForeArm",
    "LeftHand",
    "LeftIndex1",
    "LeftIndex2",
    "RightClavicle",
    "RightArm",
    "RightForeArm",
    "RightHand",
    "RightIndex1",
    "RightIndex2",
    "LeftPinky1",
    "LeftPinky2",
    "LeftPinky3",
    "RightPinky1",
];

/// Row-vector 4x4 affine matrix (`rows[3]` = translation).
pub type Mat4 = [[f32; 4]; 4];

/// Which blind-dog animation clip to evaluate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DogClip {
    Idle,
    Walk,
    Run,
    Attack,
    Jump,
    Death,
}

/// Deterministic simulation inputs that pick a dog's animation state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DogMotionInput {
    pub speed_mps: f32,
    pub airborne: bool,
    pub attacking: bool,
    pub dead: bool,
}

impl DogClip {
    /// Total transition function from deterministic sim state to clip.
    pub fn select(input: DogMotionInput) -> Self {
        if input.dead {
            Self::Death
        } else if input.attacking {
            Self::Attack
        } else if input.airborne {
            Self::Jump
        } else if input.speed_mps > 2.2 {
            // 0.26g normal walk is ~3.3 m/s, which is a dog trot/run (CoP's
            // `stand_walk_fwd_0` is authored for a slow ~1.1 m/s stroll).
            Self::Run
        } else if input.speed_mps > 0.25 {
            Self::Walk
        } else {
            Self::Idle
        }
    }

    /// Speed-matched playback rate multiplier so paws don't ice-skate.
    pub fn playback_rate(self, speed_mps: f32) -> f32 {
        match self {
            Self::Walk => (speed_mps / 1.1).clamp(0.75, 2.2),
            Self::Run => (speed_mps / 4.8).clamp(0.75, 1.35),
            _ => 1.0,
        }
    }

    pub const fn baked(self) -> &'static BakedClip {
        match self {
            Self::Idle => &data::CLIP_IDLE,
            Self::Walk => &data::CLIP_WALK,
            Self::Run => &data::CLIP_RUN,
            Self::Attack => &data::CLIP_ATTACK,
            Self::Jump => &data::CLIP_JUMP,
            Self::Death => &data::CLIP_DEATH,
        }
    }

    pub const fn loops(self) -> bool {
        !matches!(self, Self::Death)
    }
}

/// Evaluated 33-bone dog pose in model space.
#[derive(Clone, Copy, Debug)]
pub struct DogPose {
    pub model_bones: [Mat4; DOG_BONE_COUNT],
}

impl DogPose {
    /// Evaluate `clip` at `time_ms` (deterministic, zero allocation).
    pub fn evaluate(clip: DogClip, time_ms: u32) -> Self {
        Self::evaluate_scaled(clip, time_ms, 1.0)
    }

    /// Evaluate `clip` at `time_ms` with an explicit playback rate multiplier.
    pub fn evaluate_scaled(clip: DogClip, time_ms: u32, rate: f32) -> Self {
        Self::evaluate_phase(clip, (time_ms as f32 * 0.001) * rate, time_ms)
    }

    /// Evaluate `clip` at a continuous accumulated phase in seconds (`phase_s`), avoiding
    /// time-warp scrubbing when playback rate changes dynamically.
    pub fn evaluate_phase(clip: DogClip, phase_s: f32, collapse_ms: u32) -> Self {
        let baked = clip.baked();
        let frames = usize::from(baked.frames).max(1);
        let t_frames = phase_s * baked.fps * baked.speed;
        let (f0, f1, alpha) = if frames == 1 {
            (0usize, 0usize, 0.0f32)
        } else if clip.loops() {
            let wrapped = rem_euclid_f32(t_frames, frames as f32);
            let i0 = (wrapped as usize) % frames;
            let i1 = (i0 + 1) % frames;
            (i0, i1, wrapped - (i0 as f32))
        } else {
            let max_f = (frames - 1) as f32;
            let clamped = if t_frames < 0.0 {
                0.0
            } else if t_frames > max_f {
                max_f
            } else {
                t_frames
            };
            let i0 = (clamped as usize).min(frames - 1);
            let i1 = (i0 + 1).min(frames - 1);
            (i0, i1, clamped - (i0 as f32))
        };

        let mut model_bones = [IDENTITY; DOG_BONE_COUNT];
        let base0 = f0 * DOG_BONE_COUNT;
        let base1 = f1 * DOG_BONE_COUNT;

        for b in 0..DOG_BONE_COUNT {
            let k0 = baked.keys[base0 + b];
            let k1 = baked.keys[base1 + b];
            let local = interp_key(k0, k1, alpha);
            let parent = DOG_PARENTS[b];
            model_bones[b] = if parent < 0 {
                local
            } else {
                mul_mat4(local, model_bones[parent as usize])
            };
        }

        // CoP's `death_init` is only a 0.33 s flinch before X-Ray handed off to
        // ODE ragdoll physics. Collapse the dog smoothly onto its side on the
        // ground over 420 ms so dead dogs lie flat instead of standing upright.
        if clip == DogClip::Death {
            let u = ((collapse_ms as f32) / 420.0).clamp(0.0, 1.0);
            let ease = u * u;
            let fall = death_collapse_xform(ease);
            for m in &mut model_bones {
                *m = mul_mat4(*m, fall);
            }
        }

        Self { model_bones }
    }

    /// Blend smoothly from `self` toward `other` (`alpha` in `0.0..=1.0`) with Gram-Schmidt
    /// orthonormalization of each bone's 3x3 basis so clip transitions never snap or shear.
    pub fn blend(&self, other: &Self, alpha: f32) -> Self {
        let a = alpha.clamp(0.0, 1.0);
        let inv = 1.0 - a;
        let mut out = [IDENTITY; DOG_BONE_COUNT];
        for b in 0..DOG_BONE_COUNT {
            let m0 = self.model_bones[b];
            let m1 = other.model_bones[b];
            let mut r0 = [m0[0][0] * inv + m1[0][0] * a, m0[0][1] * inv + m1[0][1] * a, m0[0][2] * inv + m1[0][2] * a];
            let mut r1 = [m0[1][0] * inv + m1[1][0] * a, m0[1][1] * inv + m1[1][1] * a, m0[1][2] * inv + m1[1][2] * a];
            let l0 = sqrt_f32(r0[0] * r0[0] + r0[1] * r0[1] + r0[2] * r0[2]);
            if l0 > 1e-6 {
                r0 = [r0[0] / l0, r0[1] / l0, r0[2] / l0];
            } else {
                r0 = [m1[0][0], m1[0][1], m1[0][2]];
            }
            let dot = r0[0] * r1[0] + r0[1] * r1[1] + r0[2] * r1[2];
            r1 = [r1[0] - r0[0] * dot, r1[1] - r0[1] * dot, r1[2] - r0[2] * dot];
            let l1 = sqrt_f32(r1[0] * r1[0] + r1[1] * r1[1] + r1[2] * r1[2]);
            if l1 > 1e-6 {
                r1 = [r1[0] / l1, r1[1] / l1, r1[2] / l1];
            } else {
                r1 = [m1[1][0], m1[1][1], m1[1][2]];
            }
            let r2 = [
                r0[1] * r1[2] - r0[2] * r1[1],
                r0[2] * r1[0] - r0[0] * r1[2],
                r0[0] * r1[1] - r0[1] * r1[0],
            ];
            let t = [m0[3][0] * inv + m1[3][0] * a, m0[3][1] * inv + m1[3][1] * a, m0[3][2] * inv + m1[3][2] * a];
            out[b] = [
                [r0[0], r0[1], r0[2], 0.0],
                [r1[0], r1[1], r1[2], 0.0],
                [r2[0], r2[1], r2[2], 0.0],
                [t[0], t[1], t[2], 1.0],
            ];
        }
        Self { model_bones: out }
    }

    /// Compute the 33 compensated skinning matrices for 0.26g's renderer:
    /// `M_sent[d] = HUMAN_BIND[d] * DOG_BIND_INV[d] * model_bones[d]`.
    pub fn skinning_matrices(&self) -> [(u8, [f32; 16]); DOG_BONE_COUNT] {
        let mut out = [(0u8, [0.0f32; 16]); DOG_BONE_COUNT];
        for d in 0..DOG_BONE_COUNT {
            // Row-vector: v_bind * inv(HUMAN_BIND) * (HUMAN_BIND * DOG_BIND_INV * M_dog)
            //           = v_bind * DOG_BIND_INV * M_dog.
            let delta = mul_mat4(data::DOG_BIND_INV[d], self.model_bones[d]);
            let sent = mul_mat4(data::HUMAN_BIND[d], delta);
            out[d] = (DOG_TO_HUMAN[d], flatten(sent));
        }
        out
    }

    /// Compute the raw model-space dog bone transforms mapped to 0.26g bone indices
    /// (for deterministic hitbox positioning in `recompute_damage_collision_bones`).
    pub fn hitbox_matrices(&self) -> [(u8, [f32; 16]); DOG_BONE_COUNT] {
        let mut out = [(0u8, [0.0f32; 16]); DOG_BONE_COUNT];
        for d in 0..DOG_BONE_COUNT {
            out[d] = (DOG_TO_HUMAN[d], flatten(self.model_bones[d]));
        }
        out
    }
}

pub const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Row-vector matrix product `a * b` (applies `a`, then `b`).
pub fn mul_mat4(a: Mat4, b: Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[r][c] = a[r][0] * b[0][c]
                + a[r][1] * b[1][c]
                + a[r][2] * b[2][c]
                + a[r][3] * b[3][c];
        }
    }
    out
}

/// Transform a 3D point by a row-vector affine matrix `p * m`.
pub fn transform_point(p: [f32; 3], m: Mat4) -> [f32; 3] {
    [
        p[0] * m[0][0] + p[1] * m[1][0] + p[2] * m[2][0] + m[3][0],
        p[0] * m[0][1] + p[1] * m[1][1] + p[2] * m[2][1] + m[3][1],
        p[0] * m[0][2] + p[1] * m[1][2] + p[2] * m[2][2] + m[3][2],
    ]
}

fn flatten(m: Mat4) -> [f32; 16] {
    [
        m[0][0], m[0][1], m[0][2], m[0][3], m[1][0], m[1][1], m[1][2], m[1][3], m[2][0], m[2][1],
        m[2][2], m[2][3], m[3][0], m[3][1], m[3][2], m[3][3],
    ]
}

fn rem_euclid_f32(x: f32, m: f32) -> f32 {
    let q = (x / m) as i32 as f32;
    let r = x - q * m;
    if r < 0.0 { r + m } else { r }
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    // Fast, deterministic Newton-Raphson (no libm needed in no_std).
    let mut g = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    for _ in 0..4 {
        g = 0.5 * (g + x / g);
    }
    g
}

/// Deterministic `sin`/`cos` on `[0, pi/2]` via Taylor polynomial (`no_std`).
fn sin_cos_small(theta: f32) -> (f32, f32) {
    let t2 = theta * theta;
    let s = theta * (1.0 - t2 * (1.0 / 6.0 - t2 * (1.0 / 120.0 - t2 / 5040.0)));
    let c = 1.0 - t2 * (0.5 - t2 * (1.0 / 24.0 - t2 / 720.0));
    (s, c)
}

/// Rigid collapse transform that pivots the dog about its paw line (`y = 0.14`)
/// by ~88 degrees onto its side so the dead body rests flat on the ground.
fn death_collapse_xform(ease: f32) -> Mat4 {
    const ROLL_MAX: f32 = 1.535; // ~88 degrees onto side
    const PIVOT_Y: f32 = 0.14;
    let angle = ROLL_MAX * ease;
    let (s, c) = sin_cos_small(angle);
    // Row-vector roll around +Z, pivoting at (0, PIVOT_Y, 0), settling slightly down.
    let drop_y = -0.02 * ease;
    let ty = -PIVOT_Y * c + PIVOT_Y + drop_y;
    let tx = PIVOT_Y * s;
    [
        [c, s, 0.0, 0.0],
        [-s, c, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [tx, ty, 0.0, 1.0],
    ]
}

/// Convert X-Ray quaternion `(x, y, z, w)` and translation into a row-vector 4x4 matrix.
/// Matches `soc/codec/skeleton.rs` (`Fmatrix::rotation(Fquaternion)`).
fn quat_pos_to_mat4(q: [f32; 4], pos: [f32; 3]) -> Mat4 {
    let [x, y, z, w] = q;
    let xx = x * x;
    let yy = y * y;
    let zz = z * z;
    let xy = x * y;
    let xz = x * z;
    let yz = y * z;
    let wx = w * x;
    let wy = w * y;
    let wz = w * z;
    // `Fmatrix::mk_xform`: X-Ray's quaternion to row-vector basis (matches
    // `resource-porter/src/soc/convert/animation.rs::quaternion_basis`).
    [
        [1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy), 0.0],
        [2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx), 0.0],
        [2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy), 0.0],
        [pos[0], pos[1], pos[2], 1.0],
    ]
}

fn interp_key(k0: BoneKey, k1: BoneKey, alpha: f32) -> Mat4 {
    const Q_SCALE: f32 = 1.0 / 32767.0;
    const P_SCALE: f32 = 1.0 / 10000.0;

    let q0 = [
        k0.rot[0] as f32 * Q_SCALE,
        k0.rot[1] as f32 * Q_SCALE,
        k0.rot[2] as f32 * Q_SCALE,
        k0.rot[3] as f32 * Q_SCALE,
    ];
    let mut q1 = [
        k1.rot[0] as f32 * Q_SCALE,
        k1.rot[1] as f32 * Q_SCALE,
        k1.rot[2] as f32 * Q_SCALE,
        k1.rot[3] as f32 * Q_SCALE,
    ];
    let dot = q0[0] * q1[0] + q0[1] * q1[1] + q0[2] * q1[2] + q0[3] * q1[3];
    if dot < 0.0 {
        for c in &mut q1 {
            *c = -*c;
        }
    }
    let inv = 1.0 - alpha;
    let mut q = [
        q0[0] * inv + q1[0] * alpha,
        q0[1] * inv + q1[1] * alpha,
        q0[2] * inv + q1[2] * alpha,
        q0[3] * inv + q1[3] * alpha,
    ];
    let len = sqrt_f32(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    if len > 1e-6 {
        let inv_len = 1.0 / len;
        for c in &mut q {
            *c *= inv_len;
        }
    } else {
        q = [0.0, 0.0, 0.0, 1.0];
    }

    let pos = [
        (k0.pos[0] as f32 * inv + k1.pos[0] as f32 * alpha) * P_SCALE,
        (k0.pos[1] as f32 * inv + k1.pos[1] as f32 * alpha) * P_SCALE,
        (k0.pos[2] as f32 * inv + k1.pos[2] as f32 * alpha) * P_SCALE,
    ];
    quat_pos_to_mat4(q, pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invert_rigid_mat4(m: Mat4) -> Mat4 {
        let inv_r = [
            [m[0][0], m[1][0], m[2][0]],
            [m[0][1], m[1][1], m[2][1]],
            [m[0][2], m[1][2], m[2][2]],
        ];
        let t = m[3];
        let inv_t = [
            -(t[0] * inv_r[0][0] + t[1] * inv_r[1][0] + t[2] * inv_r[2][0]),
            -(t[0] * inv_r[0][1] + t[1] * inv_r[1][1] + t[2] * inv_r[2][1]),
            -(t[0] * inv_r[0][2] + t[1] * inv_r[1][2] + t[2] * inv_r[2][2]),
        ];
        [
            [inv_r[0][0], inv_r[0][1], inv_r[0][2], 0.0],
            [inv_r[1][0], inv_r[1][1], inv_r[1][2], 0.0],
            [inv_r[2][0], inv_r[2][1], inv_r[2][2], 0.0],
            [inv_t[0], inv_t[1], inv_t[2], 1.0],
        ]
    }

    #[test]
    fn clip_selection_is_total_and_prioritised() {
        assert_eq!(
            DogClip::select(DogMotionInput {
                speed_mps: 6.0,
                airborne: true,
                attacking: true,
                dead: true,
            }),
            DogClip::Death
        );
        assert_eq!(
            DogClip::select(DogMotionInput {
                speed_mps: 6.0,
                airborne: true,
                attacking: true,
                dead: false,
            }),
            DogClip::Attack
        );
        assert_eq!(
            DogClip::select(DogMotionInput {
                speed_mps: 5.0,
                airborne: false,
                attacking: false,
                dead: false,
            }),
            DogClip::Run
        );
        assert_eq!(
            DogClip::select(DogMotionInput {
                speed_mps: 1.5,
                airborne: false,
                attacking: false,
                dead: false,
            }),
            DogClip::Walk
        );
        assert_eq!(
            DogClip::select(DogMotionInput {
                speed_mps: 0.0,
                airborne: false,
                attacking: false,
                dead: false,
            }),
            DogClip::Idle
        );
    }

    #[test]
    fn skinning_cancels_human_bind_pose_exactly() {
        let pose = DogPose::evaluate(DogClip::Run, 250);
        let skin = pose.skinning_matrices();
        let test_pt = [0.05f32, 0.42, 0.18];

        for d in 0..DOG_BONE_COUNT {
            let (h_idx, sent_flat) = skin[d];
            assert_eq!(h_idx, DOG_TO_HUMAN[d]);
            assert!((h_idx as usize) < HUMAN_BONE_COUNT);

            let sent: Mat4 = [
                [sent_flat[0], sent_flat[1], sent_flat[2], sent_flat[3]],
                [sent_flat[4], sent_flat[5], sent_flat[6], sent_flat[7]],
                [sent_flat[8], sent_flat[9], sent_flat[10], sent_flat[11]],
                [sent_flat[12], sent_flat[13], sent_flat[14], sent_flat[15]],
            ];

            // GPU computes: test_pt * inv(HUMAN_BIND[d]) * sent
            let human_inv = invert_rigid_mat4(data::HUMAN_BIND[d]);
            let gpu_xform = mul_mat4(human_inv, sent);
            let actual = transform_point(test_pt, gpu_xform);

            // Desired CoP skinning: test_pt * DOG_BIND_INV[d] * model_bones[d]
            let want_xform = mul_mat4(data::DOG_BIND_INV[d], pose.model_bones[d]);
            let expected = transform_point(test_pt, want_xform);

            for axis in 0..3 {
                assert!(
                    (actual[axis] - expected[axis]).abs() < 1e-3,
                    "bone {d} axis {axis}: actual={} expected={}",
                    actual[axis],
                    expected[axis]
                );
            }
        }
    }

    #[test]
    fn all_clips_evaluate_finite_orthonormal_bones() {
        for clip in [
            DogClip::Idle,
            DogClip::Walk,
            DogClip::Run,
            DogClip::Attack,
            DogClip::Jump,
            DogClip::Death,
        ] {
            for t in [0u32, 100, 500, 1500] {
                let pose = DogPose::evaluate(clip, t);
                for (b, m) in pose.model_bones.iter().enumerate() {
                    for row in m {
                        for &v in row {
                            assert!(v.is_finite(), "non-finite in {clip:?} t={t} bone={b}");
                        }
                    }
                    // Each basis row has unit length
                    for r in 0..3 {
                        let len = sqrt_f32(m[r][0] * m[r][0] + m[r][1] * m[r][1] + m[r][2] * m[r][2]);
                        assert!(
                            (len - 1.0).abs() < 0.02,
                            "non-unit basis in {clip:?} t={t} bone={b} row={r}: len={len}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn death_collapses_dog_onto_ground() {
        let start = DogPose::evaluate(DogClip::Death, 0);
        let fallen = DogPose::evaluate(DogClip::Death, 500);
        // At t=500ms, the dog has rolled ~88 deg onto its side: pelvis & head sit low (y < 0.35 m).
        let pelvis_y = fallen.model_bones[0][3][1];
        let head_y = fallen.model_bones[15][3][1];
        assert!(pelvis_y < 0.35, "pelvis still standing: y={pelvis_y}");
        assert!(head_y < 0.35, "head still standing: y={head_y}");
        // At t=0ms, collapse hasn't started yet (or stub is at 0).
        assert!(fallen.model_bones[0][3][1] <= start.model_bones[0][3][1] + 0.2);
    }
}
