//! The calm holds: for each kind of gun, where the left hand of a calm man lies on it and how its
//! fingers close.
//!
//! A row is one shape of handguard; its guns are the items of that shape. The numbers are made for a
//! man who carries the gun across his body with the muzzle low: the hand lies under the handguard in
//! line with the forearm that comes from there (docs/notes/calm_walk.md).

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

/// A calm man's left hand on a gun.
pub struct Hold {
    /// The dict ids of the guns.
    guns: &'static [u16],
    /// On the bone of the gun's model that its aiming place hangs on.
    pub hand: Affine,
    /// Each joint in the one before it, as the finger corrector has them.
    pub fingers: [Affine; FINGERS],
}

const HOLDS: [Hold; 1] = [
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
    ),
];

impl Hold {
    pub fn of(gun: DictId) -> Option<&'static Hold> {
        static TABLE: [Hold; HOLDS.len()] = HOLDS;
        TABLE.iter().find(|hold| hold.guns.contains(&gun.get()))
    }

    const fn new(guns: &'static [u16], (turn, place): (Turn, [f32; 3]), turns: [Turn; FINGERS]) -> Hold {
        let mut fingers = [Affine::IDENTITY; FINGERS];
        let mut at = 0;
        while at < FINGERS {
            fingers[at] = placed(turns[at], JOINTS[at]);
            at += 1;
        }
        Hold { guns, hand: placed(turn, place), fingers }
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
            for Affine { x, y, z, .. } in core::iter::once(&hold.hand).chain(&hold.fingers) {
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
