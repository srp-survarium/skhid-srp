//! Default synthetic 33-bone stub so `cargo test --workspace`, clippy, and
//! `link_026g.py` build cleanly without a local Call of Pripyat installation.
//! Local builds with CoP replace this file in a staged copy (or set
//! `SRP_COP_DOG_DATA` under Cargo).

pub const DOG_BONE_COUNT: usize = 33;
pub const DOG_TO_HUMAN: [u8; DOG_BONE_COUNT] = [
    1, 2, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 39, 40, 42, 44, 46, 48, 49, 53, 54, 17, 18,
    19, 21, 22, 23, 62, 63, 64, 34,
];
pub const DOG_PARENTS: [i8; DOG_BONE_COUNT] = [
    -1, 0, 1, 2, 3, 4, 0, 6, 7, 8, 9, 0, 11, 12, 13, 14, 15, 14, 17, 18, 19, 20, 21, 14, 23, 24,
    25, 26, 27, 0, 29, 30, 31,
];
const ID4: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];
pub const DOG_BIND_INV: [[[f32; 4]; 4]; DOG_BONE_COUNT] = [ID4; DOG_BONE_COUNT];
pub const HUMAN_BIND: [[[f32; 4]; 4]; DOG_BONE_COUNT] = [ID4; DOG_BONE_COUNT];

#[derive(Clone, Copy, Debug)]
pub struct BoneKey {
    pub rot: [i16; 4],
    pub pos: [i16; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct BakedClip {
    pub frames: u16,
    pub fps: f32,
    pub speed: f32,
    pub keys: &'static [BoneKey],
}

const STUB_KEYS: &[BoneKey] = &[BoneKey {
    rot: [0, 0, 0, 32767],
    pos: [0, 0, 0],
}; DOG_BONE_COUNT];
pub const CLIP_IDLE: BakedClip = BakedClip {
    frames: 1,
    fps: 30.0,
    speed: 1.0,
    keys: STUB_KEYS,
};
pub const CLIP_WALK: BakedClip = BakedClip {
    frames: 1,
    fps: 30.0,
    speed: 1.0,
    keys: STUB_KEYS,
};
pub const CLIP_RUN: BakedClip = BakedClip {
    frames: 1,
    fps: 30.0,
    speed: 1.0,
    keys: STUB_KEYS,
};
pub const CLIP_ATTACK: BakedClip = BakedClip {
    frames: 1,
    fps: 30.0,
    speed: 1.0,
    keys: STUB_KEYS,
};
pub const CLIP_JUMP: BakedClip = BakedClip {
    frames: 1,
    fps: 30.0,
    speed: 1.0,
    keys: STUB_KEYS,
};
pub const CLIP_DEATH: BakedClip = BakedClip {
    frames: 1,
    fps: 30.0,
    speed: 1.0,
    keys: STUB_KEYS,
};
