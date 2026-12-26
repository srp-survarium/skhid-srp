//! The shapes the things that are not in a map's bake cast their occlusion by (docs/notes/baked-ao.md, 7): a
//! person's capsules on the bones, and every other model's boxes. `mover-shapes` (the `ao-bake` crate) derives both
//! from the game's meshes and writes the boxes' file; the game (client patch 446) reads them through this module.
//!
//! ```text
//! 0    "SRPMOVER"
//! 8    u32 version (1); u32 models; u32 boxes; u32 0
//! 24   the models by their key, lowest first, each: u64 key ([`key`]); u32 its first box; u32 how many
//!      the boxes, each: u32 the bone it moves with (0 for a model without bones); f32 x 3 its centre; f32 x 3 half
//!      its sides, in the mesh's own space; f32 the share of the rays through it that its mesh stops
//! ```

use crate::Error;

pub const MAGIC: [u8; 8] = *b"SRPMOVER";
pub const VERSION: u32 = 1;
pub const HEADER_LEN: usize = 24;
pub const MODEL_LEN: usize = 16;
pub const BOX_LEN: usize = 32;
/// The most boxes a model has.
pub const MOST_BOXES: usize = 6;

/// Two spheres and what lies between them, each on a bone: in the mesh's own space, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    /// The bone's place in the person's bind pose, which is its matrix's in the drawn palette.
    pub bone: u8,
    pub a: [f32; 3],
    pub a_radius: f32,
    pub b: [f32; 3],
    pub b_radius: f32,
}

/// How many bones a person's model has at least (69, and one more on 17 helmets). No other model has 60.
pub const PERSON_BONES: usize = 69;

const fn capsule(bone: u8, a: [f32; 3], a_radius: f32, b: [f32; 3], b_radius: f32) -> Capsule {
    Capsule {
        bone,
        a,
        a_radius,
        b,
        b_radius,
    }
}

/// A person: `scripts/mover-shapes/fit_person.py`'s fit to every outfit's mesh in the game at once. The bind pose
/// and the bones' order are one for all outfits, so one set serves them.
pub const PERSON: [Capsule; 16] = [
    // Head
    capsule(
        44,
        [0.0, 1.6343, 0.0436],
        0.0987,
        [0.0, 1.7016, -0.0102],
        0.1081,
    ),
    // Hip
    capsule(
        1,
        [-0.0464, 0.9386, 0.0128],
        0.151,
        [0.0464, 0.9386, 0.0128],
        0.151,
    ),
    // Spin
    capsule(
        7,
        [0.0255, 1.1838, 0.0102],
        0.1786,
        [-0.0255, 1.1838, 0.0102],
        0.1786,
    ),
    // Chest
    capsule(
        19,
        [-0.0803, 1.3736, -0.0267],
        0.1675,
        [0.0803, 1.3736, -0.0267],
        0.1675,
    ),
    // RightArm
    capsule(
        23,
        [0.1619, 1.4419, -0.0401],
        0.1005,
        [0.3338, 1.2332, -0.025],
        0.072,
    ),
    // LeftArm
    capsule(
        49,
        [-0.1619, 1.4419, -0.0401],
        0.1005,
        [-0.3338, 1.2332, -0.025],
        0.072,
    ),
    // RightForeArm
    capsule(
        25,
        [0.3528, 1.22, -0.0271],
        0.0735,
        [0.5449, 1.0322, 0.0483],
        0.0379,
    ),
    // LeftForeArm
    capsule(
        51,
        [-0.3528, 1.22, -0.0271],
        0.0735,
        [-0.5449, 1.0322, 0.0483],
        0.0379,
    ),
    // RightHand
    capsule(
        28,
        [0.5612, 1.0093, 0.0591],
        0.0439,
        [0.5845, 0.9145, 0.0848],
        0.0511,
    ),
    // LeftHand
    capsule(
        52,
        [-0.5612, 1.0093, 0.0591],
        0.0439,
        [-0.5845, 0.9145, 0.0848],
        0.0511,
    ),
    // RightUpLeg
    capsule(
        6,
        [0.0943, 0.8573, 0.0155],
        0.1211,
        [0.1407, 0.5199, -0.0095],
        0.0832,
    ),
    // LeftUpLeg
    capsule(
        5,
        [-0.0943, 0.8573, 0.0155],
        0.1211,
        [-0.1407, 0.5199, -0.0095],
        0.0832,
    ),
    // RightLeg
    capsule(
        15,
        [0.1318, 0.5504, -0.0294],
        0.0877,
        [0.1622, 0.1214, -0.0861],
        0.0562,
    ),
    // LeftLeg
    capsule(
        10,
        [-0.1318, 0.5504, -0.0294],
        0.0877,
        [-0.1622, 0.1214, -0.0861],
        0.0562,
    ),
    // RightFoot
    capsule(
        16,
        [0.1562, 0.0652, -0.0823],
        0.0676,
        [0.1951, 0.0362, 0.0955],
        0.0537,
    ),
    // LeftFoot
    capsule(
        11,
        [-0.1562, 0.0652, -0.0823],
        0.0676,
        [-0.1951, 0.0362, 0.0955],
        0.0537,
    ),
];

/// The power a person's capsules are summed with: `(sum of share^P)^(1/P)`. The share they cover together is at
/// least the largest one's and at most their sum; this lies between the two for any P of 1 and more, does not
/// depend on the distance, and 1.35 is where it neither over- nor understates the posed meshes (`mover-check`).
pub const PERSON_POWER: f32 = 1.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    pub bone: u32,
    pub centre: [f32; 3],
    pub half: [f32; 3],
    /// The share of the rays through it, of every direction, that the mesh in it stops: what it closes of a point's
    /// half sphere is this much of what a solid box would.
    pub solid: f32,
}

/// What names a model in the file: FNV-1a over its bounds' bits as the game holds them (the union of its own and its
/// surfaces' `bounding_box`, lowest corner first), and with it each surface's triangle count, whatever their order
/// (many weapons have one and the same default bounds).
pub fn key(bounds: [f32; 6], triangles: impl Iterator<Item = u32>) -> u64 {
    fn hash(bytes: impl Iterator<Item = u8>) -> u64 {
        bytes.fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
        })
    }
    let bounds = hash(
        bounds
            .iter()
            .flat_map(|value| value.to_bits().to_le_bytes()),
    );
    triangles.fold(bounds, |sum, count| {
        sum.wrapping_add(hash(count.to_le_bytes().into_iter()))
    })
}

fn word(bytes: &[u8], at: usize) -> u32 {
    let mut four = [0; 4];
    four.copy_from_slice(&bytes[at..at + 4]);
    u32::from_le_bytes(four)
}

/// The boxes' file, checked whole once.
#[derive(Clone, Copy)]
pub struct Shapes<'a> {
    models: &'a [u8],
    boxes: &'a [u8],
}

impl<'a> Shapes<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        let header = bytes.get(..HEADER_LEN).ok_or(Error::Short)?;
        if header[..8] != MAGIC {
            return Err(Error::Magic);
        }
        if word(header, 8) != VERSION {
            return Err(Error::Version(word(header, 8)));
        }
        let (models, boxes) = (word(header, 12) as usize, word(header, 16) as usize);
        let split = models.checked_mul(MODEL_LEN).ok_or(Error::Short)?;
        let length = boxes
            .checked_mul(BOX_LEN)
            .and_then(|boxes| boxes.checked_add(split));
        let body = &bytes[HEADER_LEN..];
        if length != Some(body.len()) {
            return Err(Error::Short);
        }
        let (models, rest) = body.split_at(split);
        let shapes = Self {
            models,
            boxes: rest,
        };
        let mut before = None;
        for (key, first, count) in (0..models.len() / MODEL_LEN).map(|at| shapes.model(at)) {
            let inside = first.checked_add(count).is_some_and(|end| end <= boxes);
            if before.is_some_and(|before| before >= key) || !inside || count > MOST_BOXES {
                return Err(Error::Layout);
            }
            before = Some(key);
        }
        let sound = |shape: Box3| {
            shape.bone < 256
                && shape.centre.iter().all(|c| c.is_finite())
                && shape.half.iter().all(|h| h.is_finite() && *h > 0.0)
                && (0.0..=1.0).contains(&shape.solid)
        };
        if !(0..boxes).all(|at| sound(shapes.shape(at))) {
            return Err(Error::Layout);
        }
        Ok(shapes)
    }

    fn model(&self, at: usize) -> (u64, usize, usize) {
        let record = &self.models[at * MODEL_LEN..];
        let key = u64::from(word(record, 0)) | u64::from(word(record, 4)) << 32;
        (key, word(record, 8) as usize, word(record, 12) as usize)
    }

    fn shape(&self, at: usize) -> Box3 {
        let record = &self.boxes[at * BOX_LEN..];
        let three =
            |at: usize| core::array::from_fn(|axis| f32::from_bits(word(record, at + 4 * axis)));
        Box3 {
            bone: word(record, 0),
            centre: three(4),
            half: three(16),
            solid: f32::from_bits(word(record, 28)),
        }
    }

    /// The boxes of the model of this [`key`]; none for one the file does not have.
    pub fn of(&self, wanted: u64) -> Option<impl ExactSizeIterator<Item = Box3> + 'a> {
        let (mut low, mut high) = (0, self.models.len() / MODEL_LEN);
        while low < high {
            let middle = (low + high) / 2;
            let (key, first, count) = self.model(middle);
            match key.cmp(&wanted) {
                core::cmp::Ordering::Less => low = middle + 1,
                core::cmp::Ordering::Greater => high = middle,
                core::cmp::Ordering::Equal => {
                    let shapes = *self;
                    return Some((first..first + count).map(move |at| shapes.shape(at)));
                }
            }
        }
        None
    }
}

/// The file's header for so many models and boxes.
pub fn header(models: u32, boxes: u32) -> [u8; HEADER_LEN] {
    let mut bytes = [0; HEADER_LEN];
    bytes[..8].copy_from_slice(&MAGIC);
    for (at, value) in [VERSION, models, boxes].into_iter().enumerate() {
        bytes[8 + 4 * at..12 + 4 * at].copy_from_slice(&value.to_le_bytes());
    }
    bytes
}
