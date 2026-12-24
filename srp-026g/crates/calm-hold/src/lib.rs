//! The calm holds (docs/notes/calm_walk.md): for each kind of gun, where the left hand of a calm man of a
//! mission lies on it, how its fingers close, how his left elbow stands and where his right forefinger lies.
//!
//! A row is one shape of handguard; its guns are the items of that shape. The numbers are made for a
//! man who carries the gun across his body with the muzzle low: the hand lies under the handguard in
//! line with the forearm that comes from there (docs/notes/calm_walk.md). The clips have the AK-74N's
//! left elbow; a row says by how much its own gun's is turned from where the game then has it.
//!
//! Pure Rust, no engine pointers and no allocation: exe patch 608 puts the hands there, and srp's servers
//! ask whether a gun that they give to a calm man has a hold. A gun without a row is held as for aiming,
//! which folds the wrist of a man who carries it low.

#![cfg_attr(not(test), no_std)]

use weapon_modules::{Affine, DictId, FINGERS};

/// A turn, a unit quaternion: w, x, y, z.
type Turn = [f32; 4];

/// Where a finger's three joints are in the joint before each, the first one's in the hand: the
/// game's own skeleton of a man. Thumb, index, middle, ring and little finger.
const JOINTS: [[f32; 3]; FINGERS] = [
    [0.02635, -0.01285, -0.02471],
    [0.03006, 0.0, 0.0],
    [0.04198, 0.0, 0.0],
    [0.08117, 0.00899, -0.02723],
    [0.03953, 0.0, 0.0],
    [0.02965, 0.0, 0.0],
    [0.08354, 0.00976, -0.004],
    [0.04084, 0.0, 0.0],
    [0.03251, 0.0, 0.0],
    [0.08404, 0.00397, 0.01686],
    [0.03882, 0.0, 0.0],
    [0.02518, 0.0, 0.0],
    [0.0794, -0.00657, 0.03527],
    [0.02977, 0.0, 0.0],
    [0.0202, 0.0, 0.0],
];

/// The same of the right forefinger.
const FOREFINGER: [[f32; 3]; 3] = [[-0.08133, -0.00918, 0.02666], [-0.03954, 0.0, 0.0], [-0.02965, 0.0, 0.0]];

/// How a calm man's hands lie on a gun.
pub struct Hold {
    /// The dict ids of the guns.
    guns: &'static [u16],
    /// The left hand, on the bone of the gun's model that its aiming place hangs on.
    pub hand: Affine,
    /// Each joint in the one before it, as the finger corrector has them.
    pub fingers: [Affine; FINGERS],
    /// By how many degrees the left elbow is turned about the line from shoulder to hand.
    pub elbow: f32,
    /// The right hand's forefinger on the side of the gun, each joint in the one before it.
    pub forefinger: [Affine; 3],
}

const HOLDS: [Hold; 4] = [
    // AK-74N
    Hold::new(
        &[306],
        ([0.05324, 0.21119, 0.1895, -0.95742], [0.0741, -0.00079, -0.29195]),
        [
            [0.62821, -0.57188, 0.50593, 0.14949],
            [0.97506, -0.12456, -0.15587, -0.09719],
            [0.98867, 0.01078, -0.03672, -0.14515],
            [0.98197, -0.01448, -0.10103, -0.1591],
            [0.81306, 0.0, 0.0, -0.58217],
            [0.95563, 0.0, 0.0, -0.29458],
            [0.85596, 0.09596, -0.08278, -0.50126],
            [0.94508, 0.0, 0.0, -0.32683],
            [0.97936, 0.0, 0.0, 0.20214],
            [0.80754, 0.10599, -0.12064, -0.56753],
            [0.95861, 0.0, 0.0, -0.28472],
            [0.99998, 0.0, 0.0, 0.00699],
            [0.7305, 0.17009, -0.22183, -0.62308],
            [0.98225, 0.0, 0.0, -0.18759],
            [0.979, 0.0, 0.0, 0.20388],
        ],
        0.0,
        [[0.98232, -0.05092, 0.18004, 0.00702], [0.99875, 0.00517, -0.04721, -0.01559], [0.99925, 0.00943, -0.03023, -0.02232]],
    ),
    // AKMN
    Hold::new(
        &[80],
        ([0.05348, 0.21113, 0.18838, -0.95764], [0.0741, -0.00077, -0.29661]),
        [
            [0.62885, -0.57521, 0.50597, 0.13293],
            [0.96744, -0.13638, -0.18365, -0.10834],
            [0.98394, 0.00786, -0.07273, -0.16281],
            [0.97873, -0.01253, -0.10129, -0.17797],
            [0.81847, 0.0, 0.0, -0.57456],
            [0.95834, 0.0, 0.0, -0.28564],
            [0.85684, 0.09582, -0.08295, -0.49976],
            [0.94508, 0.0, 0.0, -0.32683],
            [0.97936, 0.0, 0.0, 0.20214],
            [0.80308, 0.10694, -0.1198, -0.57383],
            [0.96066, 0.0, 0.0, -0.27774],
            [0.9999, 0.0, 0.0, 0.01426],
            [0.72744, 0.17118, -0.221, -0.62664],
            [0.98179, 0.0, 0.0, -0.18995],
            [0.97948, 0.0, 0.0, 0.20153],
        ],
        -0.8,
        [[0.98203, -0.05103, 0.18153, 0.00773], [0.99873, 0.00431, -0.03938, -0.03113], [0.99863, 0.01497, -0.04797, 0.0143]],
    ),
    // AK-74U
    Hold::new(
        &[13],
        ([0.08746, 0.19015, 0.11238, -0.97137], [0.07119, 0.00395, -0.26072]),
        [
            [0.47248, -0.55164, 0.68705, -0.02052],
            [0.95949, -0.13426, -0.21478, -0.12338],
            [0.98438, 0.0135, -0.0611, -0.16455],
            [0.94319, 0.0021, -0.10204, -0.31618],
            [0.85611, 0.0, 0.0, -0.51679],
            [0.97574, 0.0, 0.0, -0.21893],
            [0.80364, 0.10348, -0.07315, -0.58147],
            [0.97091, 0.0, 0.0, -0.23946],
            [0.9569, 0.0, 0.0, 0.29042],
            [0.74998, 0.117, -0.10999, -0.64168],
            [0.98192, 0.0, 0.0, -0.18932],
            [0.99447, 0.0, 0.0, 0.10504],
            [0.74386, 0.16523, -0.22548, -0.60707],
            [0.96979, 0.0, 0.0, -0.24392],
            [0.98912, 0.0, 0.0, 0.14708],
        ],
        -6.2,
        [[0.98231, -0.0511, 0.17998, 0.00797], [0.99875, 0.00516, -0.0472, -0.01543], [0.99926, 0.00955, -0.03064, -0.02138]],
    ),
    // RPK
    Hold::new(
        &[222],
        ([0.04154, 0.22089, 0.17234, -0.95905], [0.07315, -0.00225, -0.31084]),
        [
            [0.64624, -0.59298, 0.46376, 0.1252],
            [0.98056, -0.14471, -0.11278, -0.06952],
            [0.99177, 0.00413, -0.02087, -0.12625],
            [0.98169, -0.0143, -0.10106, -0.16083],
            [0.81409, 0.0, 0.0, -0.58074],
            [0.95614, 0.0, 0.0, -0.2929],
            [0.85596, 0.09596, -0.08278, -0.50126],
            [0.95223, 0.0, 0.0, -0.30537],
            [0.97454, 0.0, 0.0, 0.22424],
            [0.80078, 0.10741, -0.11937, -0.57703],
            [0.96784, 0.0, 0.0, -0.25155],
            [0.99914, 0.0, 0.0, 0.04141],
            [0.7305, 0.17009, -0.22183, -0.62308],
            [0.98401, 0.0, 0.0, -0.1781],
            [0.97698, 0.0, 0.0, 0.21332],
        ],
        -5.7,
        [[0.98276, -0.05072, 0.17771, 0.00567], [0.99849, 0.00598, -0.05467, -0.00083], [0.99815, 0.00381, -0.01222, -0.05937]],
    ),
];

impl Hold {
    pub fn of(gun: DictId) -> Option<&'static Hold> {
        static TABLE: [Hold; HOLDS.len()] = HOLDS;
        TABLE.iter().find(|hold| hold.guns.contains(&gun.get()))
    }

    const fn new(guns: &'static [u16], (turn, place): (Turn, [f32; 3]), turns: [Turn; FINGERS], elbow: f32, along: [Turn; 3]) -> Hold {
        let mut fingers = [Affine::IDENTITY; FINGERS];
        let mut at = 0;
        while at < FINGERS {
            fingers[at] = placed(turns[at], JOINTS[at]);
            at += 1;
        }
        let forefinger = [placed(along[0], FOREFINGER[0]), placed(along[1], FOREFINGER[1]), placed(along[2], FOREFINGER[2])];
        Hold { guns, hand: placed(turn, place), fingers, elbow, forefinger }
    }
}

/// The turn and the place as the game's transform (row vectors).
const fn placed([w, x, y, z]: Turn, t: [f32; 3]) -> Affine {
    Affine {
        x: [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)],
        y: [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)],
        z: [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)],
        t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game copies these matrices into bones as they are: one that is no turn would bend the hand's
    /// mesh. A gun in two rows would have the first one's hold and hide the other.
    #[test]
    fn every_row_is_a_hand_and_every_gun_has_one() {
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        for hold in &HOLDS {
            for Affine { x, y, z, .. } in core::iter::once(&hold.hand).chain(&hold.fingers).chain(&hold.forefinger) {
                for (a, b, want) in [(x, x, 1.0), (y, y, 1.0), (z, z, 1.0), (x, y, 0.0), (y, z, 0.0), (z, x, 0.0)] {
                    assert!((dot(*a, *b) - want).abs() < 1e-3, "{:?}: {a:?} {b:?}", hold.guns);
                }
            }
        }
        let mut guns: Vec<u16> = HOLDS.iter().flat_map(|hold| hold.guns).copied().collect();
        let count = guns.len();
        guns.sort_unstable();
        guns.dedup();
        assert_eq!(guns.len(), count, "a gun has two calm holds");
    }
}
