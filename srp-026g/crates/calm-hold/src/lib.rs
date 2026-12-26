//! The calm holds (docs/notes/calm_walk.md): for each kind of gun, where the left hand of a calm man of a
//! mission lies on it, how its fingers close, how his left elbow stands and where his right forefinger lies.
//! A pistol is held in one hand, so its row has the forefinger only, and whose clips its man plays.
//!
//! A row of a long gun is one shape of handguard; its guns are the items of that shape. The numbers are made for a
//! man who carries the gun across his body with the muzzle low: the hand lies under the handguard in
//! line with the forearm that comes from there (docs/notes/calm_walk.md). The clips have the AK-74N's
//! left elbow; a row says by how much its own gun's is turned from where the game then has it.
//!
//! The clips that a calm man or a fallen one plays go by the gun too ([`Clips`], [`CLIP_LISTS`]).
//!
//! Pure Rust, no engine pointers and no allocation: exe patch 608 puts the hands there, patch 607 loads the
//! lists, and srp's servers number their clips and ask whether a gun that they give to a calm man has a hold. A gun without a row is held as for aiming,
//! which folds the wrist of a man who carries it low.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

pub mod arm;
pub mod carry;
pub mod right;
pub mod slung;

use core::ffi::CStr;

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

/// The pistols by the layer that the game lays on a man's body clip while he holds one. The layers differ so much
/// that each needs clips of its own (scripts/pistols/).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pistols {
    Tt33,
    Magnum,
    Mauser,
}

/// The `user_animations` lists of a mission, by [`Clips::index`]: how a calm man stands and walks, his motions,
/// and a fallen player's clips. A mission's game asks for them and its server numbers their clips in this order.
pub const CLIP_LISTS: [[&CStr; 3]; Clips::ALL.len()] = [
    [
        c"gameplay/srp/calm_walk.user_animations",
        c"gameplay/srp/motions.user_animations",
        c"gameplay/srp/downed.user_animations",
    ],
    [
        c"gameplay/srp/pistols/tt33/calm_walk.user_animations",
        c"gameplay/srp/pistols/tt33/motions.user_animations",
        c"gameplay/srp/pistols/tt33/downed.user_animations",
    ],
    [
        c"gameplay/srp/pistols/magnum/calm_walk.user_animations",
        c"gameplay/srp/pistols/magnum/motions.user_animations",
        c"gameplay/srp/pistols/magnum/downed.user_animations",
    ],
    [
        c"gameplay/srp/pistols/mauser/calm_walk.user_animations",
        c"gameplay/srp/pistols/mauser/motions.user_animations",
        c"gameplay/srp/pistols/mauser/downed.user_animations",
    ],
];

/// Whose clips a calm man or a fallen one plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clips {
    LongGun,
    Pistol(Pistols),
}

impl Clips {
    pub const ALL: [Clips; 4] =
        [Clips::LongGun, Clips::Pistol(Pistols::Tt33), Clips::Pistol(Pistols::Magnum), Clips::Pistol(Pistols::Mauser)];

    /// Its place in [`Clips::ALL`].
    pub fn index(self) -> usize {
        match self {
            Clips::LongGun => 0,
            Clips::Pistol(family) => 1 + family as usize,
        }
    }

    /// The clips of a man with `gun` in his hands. One who holds nothing that has a hold plays the long guns'.
    pub fn of(gun: Option<DictId>) -> Clips {
        gun.and_then(Hold::of).map_or(Clips::LongGun, Hold::clips)
    }
}

/// How a calm man's hands lie on a gun.
#[derive(Clone, Copy)]
pub enum Hold {
    Long(&'static LongHold),
    Pistol(&'static PistolHold),
}

/// Where the left hand of a calm man lies on a long gun.
pub struct LeftGrip {
    /// The wrist, on the bone of the gun's model that its aiming place hangs on.
    pub hand: Affine,
    /// The fingers, each joint in the one before it, as the finger corrector has them.
    pub fingers: [Affine; FINGERS],
    /// By how many degrees the elbow is turned about the line from shoulder to hand.
    pub elbow: f32,
}

/// A long gun's row. It is kept as turns, a third of the matrices' size: the game's program has little room for
/// our tables.
pub struct LongHold {
    /// The dict ids of the guns.
    guns: &'static [u16],
    hand: (Turn, [f32; 3]),
    fingers: [Turn; FINGERS],
    elbow: f32,
    forefinger: [Turn; 3],
}

/// A pistol's row.
pub struct PistolHold {
    gun: u16,
    family: Pistols,
    forefinger: [Turn; 3],
}

static LONG_GUNS: [LongHold; 18] = [
    // AK-74N
    LongHold::new(
        // with soc_vepr
        &[306, 2215],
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
    LongHold::new(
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
    LongHold::new(
        // with mp5a1, vepr
        &[13, 2270, 216],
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
    LongHold::new(
        // with vepr_12
        &[222, 2225],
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
    // Vityaz
    LongHold::new(
        // with ak_74m, g3sg1
        &[19, 3, 2292],
        ([0.06327, 0.20334, 0.14604, -0.96609], [0.07442, 0.0062, -0.28914]),
        [
            [0.54469, -0.65662, 0.52114, -0.02403],
            [0.96858, -0.24803, 0.00844, 0.01613],
            [0.92747, -0.0207, -0.27879, -0.24828],
            [0.96891, -0.00759, -0.10178, -0.2254],
            [0.83923, 0.0, 0.0, -0.54377],
            [0.96828, 0.0, 0.0, -0.24987],
            [0.85596, 0.09596, -0.08278, -0.50126],
            [0.94451, 0.0, 0.0, -0.32849],
            [0.97971, 0.0, 0.0, 0.20041],
            [0.79976, 0.10762, -0.11918, -0.57844],
            [0.96488, 0.0, 0.0, -0.26271],
            [0.99955, 0.0, 0.0, 0.02987],
            [0.74648, 0.16425, -0.22619, -0.60384],
            [0.96819, 0.0, 0.0, -0.25024],
            [0.99006, 0.0, 0.0, 0.14063],
        ],
        -0.3,
        [[0.98464, -0.04231, 0.16031, 0.05472], [0.9931, -0.00047, 0.00433, -0.11723], [0.99829, 0.01614, -0.05174, 0.0221]],
    ),
    // SKS
    LongHold::new(
        // with vss, toz_122
        &[109, 308, 12],
        ([0.01036, -0.23177, -0.17689, 0.9565], [0.07055, 0.0, -0.30838]),
        [
            [0.76603, -0.32369, 0.54454, 0.10908],
            [0.93472, -0.1811, -0.26881, -0.14578],
            [0.96519, -0.20691, 0.15619, 0.03459],
            [0.97777, -0.01199, -0.10136, -0.18318],
            [0.83179, 0.0, 0.0, -0.55509],
            [0.96481, 0.0, 0.0, -0.26296],
            [0.86695, 0.09409, -0.0849, -0.48202],
            [0.95227, 0.0, 0.0, -0.30525],
            [0.97451, 0.0, 0.0, 0.22436],
            [0.80587, 0.10635, -0.12032, -0.5699],
            [0.96866, 0.0, 0.0, -0.24839],
            [0.999, 0.0, 0.0, 0.04467],
            [0.7305, 0.17009, -0.22183, -0.62308],
            [0.98757, 0.0, 0.0, -0.15716],
            [0.97223, 0.0, 0.0, 0.23402],
        ],
        -1.3,
        [[0.97881, -0.04206, 0.19018, -0.06313], [0.99827, 0.00703, -0.05736, -0.01125], [0.99868, 0.01675, -0.04811, 0.00652]],
    ),
    // MP-153
    LongHold::new(
        &[110],
        ([0.01621, 0.20942, 0.16226, -0.96413], [0.07308, 0.00078, -0.28369]),
        [
            [0.63528, -0.52106, 0.55463, 0.13154],
            [0.93785, -0.19189, -0.22981, -0.17548],
            [0.98852, 0.01049, -0.05054, -0.14199],
            [0.98911, -0.01989, -0.10011, -0.10606],
            [0.79092, 0.0, 0.0, -0.61192],
            [0.94405, 0.0, 0.0, -0.32981],
            [0.89312, 0.08909, -0.09015, -0.4316],
            [0.89046, 0.0, 0.0, -0.45507],
            [0.99795, 0.0, 0.0, 0.06399],
            [0.80854, 0.10578, -0.12082, -0.56611],
            [0.94591, 0.0, 0.0, -0.32443],
            [0.9994, 0.0, 0.0, -0.0347],
            [0.73993, 0.16668, -0.22441, -0.61185],
            [0.99423, 0.0, 0.0, -0.10731],
            [0.95924, 0.0, 0.0, 0.28261],
        ],
        -1.9,
        [[0.96931, -0.06154, 0.17617, 0.16004], [0.99351, 0.0, 0.0, -0.11376], [0.99843, 0.01617, -0.04961, 0.02059]],
    ),
    // SPAS-12
    LongHold::new(
        // with ks_23m, mp7, vhs_2, metro_ashot, benelli_m4, msbs_carbine
        &[124, 2294, 2220, 2263, 4509, 125, 2219],
        ([0.09619, 0.2021, 0.12621, -0.96642], [0.07464, -0.01555, -0.28507]),
        [
            [0.64883, -0.45059, 0.6042, 0.10459],
            [0.96633, -0.19466, -0.09776, -0.13693],
            [0.99145, 0.00341, -0.02077, -0.12878],
            [0.98504, -0.01656, -0.10072, -0.13886],
            [0.82032, 0.0, 0.0, -0.57191],
            [0.95925, 0.0, 0.0, -0.28255],
            [0.86002, 0.09529, -0.08356, -0.49428],
            [0.93964, 0.0, 0.0, -0.34217],
            [0.98252, 0.0, 0.0, 0.18616],
            [0.8092, 0.10564, -0.12095, -0.56516],
            [0.95636, 0.0, 0.0, -0.2922],
            [1.0, 0.0, 0.0, -0.00083],
            [0.73699, 0.16776, -0.2236, -0.61539],
            [0.98709, 0.0, 0.0, -0.16018],
            [0.97294, 0.0, 0.0, 0.23104],
        ],
        -3.9,
        [[0.96969, -0.05875, 0.18845, 0.144], [0.98823, -0.00209, 0.01815, -0.1519], [0.99668, 0.02039, -0.06218, 0.04848]],
    ),
    // REM 700
    LongHold::new(
        // with toz_34, toz_66, vz58, rem_870, svu_a
        &[14, 16, 17, 2213, 15, 2271],
        ([0.0272, 0.23816, 0.15421, -0.95852], [0.07149, -0.01326, -0.29989]),
        [
            [0.63961, -0.62083, 0.43847, 0.11495],
            [0.97735, -0.20804, -0.03875, -0.00046],
            [0.917, -0.01877, -0.29735, -0.26523],
            [0.98605, -0.01731, -0.10059, -0.13147],
            [0.82535, 0.0, 0.0, -0.56462],
            [0.96172, 0.0, 0.0, -0.27404],
            [0.85596, 0.09596, -0.08278, -0.50126],
            [0.94467, 0.0, 0.0, -0.32801],
            [0.97961, 0.0, 0.0, 0.2009],
            [0.82017, 0.10323, -0.12301, -0.54912],
            [0.93988, 0.0, 0.0, -0.34152],
            [0.9986, 0.0, 0.0, -0.0528],
            [0.73643, 0.16796, -0.22345, -0.61606],
            [0.97631, 0.0, 0.0, -0.21636],
            [0.98456, 0.0, 0.0, 0.17503],
        ],
        -2.8,
        [[0.94625, -0.0666, 0.31516, 0.02905], [0.99334, 0.0, 0.0, -0.11519], [0.99831, 0.01786, -0.05415, 0.01136]],
    ),
    // SV-98
    LongHold::new(
        // with kriss_vector, fn_minimi
        &[149, 2223, 2264],
        ([0.06071, 0.22621, 0.16327, -0.95838], [0.07282, -0.0396, -0.3152]),
        [
            [0.67895, -0.50769, 0.50772, 0.1533],
            [0.95492, -0.22639, -0.16273, -0.10192],
            [0.99093, -0.06469, 0.09046, -0.07545],
            [0.98572, -0.01706, -0.10063, -0.13396],
            [0.81154, 0.0, 0.0, -0.58429],
            [0.95486, 0.0, 0.0, -0.29707],
            [0.86458, 0.09451, -0.08444, -0.48625],
            [0.95657, 0.0, 0.0, -0.29151],
            [0.97118, 0.0, 0.0, 0.23836],
            [0.81923, 0.10344, -0.12283, -0.55053],
            [0.9625, 0.0, 0.0, -0.27127],
            [0.99978, 0.0, 0.0, 0.02099],
            [0.75871, 0.15958, -0.22951, -0.58841],
            [0.98972, 0.0, 0.0, -0.14298],
            [0.96878, 0.0, 0.0, 0.24794],
        ],
        -9.7,
        [[0.9777, -0.0788, 0.19333, -0.02284], [0.99811, 0.00207, -0.02055, -0.05793], [0.9936, 0.02173, -0.07532, 0.08136]],
    ),
    // VSK-94
    LongHold::new(
        // with a9_91, famas, metro_bastard
        &[305, 303, 2291, 4502],
        ([0.04594, 0.07144, 0.14721, -0.98545], [0.0795, 0.00699, -0.22374]),
        [
            [0.43448, -0.58203, 0.66739, 0.16447],
            [0.95491, -0.02197, -0.22677, -0.19039],
            [0.92607, 0.0948, -0.17047, -0.32304],
            [0.95242, -0.00103, -0.10206, -0.28718],
            [0.82986, 0.0, 0.0, -0.55797],
            [0.96389, 0.0, 0.0, -0.26631],
            [0.85596, 0.09596, -0.08278, -0.50126],
            [0.94566, 0.0, 0.0, -0.32516],
            [0.979, 0.0, 0.0, 0.20386],
            [0.84601, 0.09709, -0.12792, -0.5084],
            [0.95031, 0.0, 0.0, -0.31129],
            [0.99978, 0.0, 0.0, -0.02085],
            [0.83779, 0.12364, -0.25072, -0.46901],
            [0.95823, 0.0, 0.0, -0.286],
            [0.9946, 0.0, 0.0, 0.10379],
        ],
        -12.8,
        [[0.97809, -0.03775, 0.19349, -0.06685], [0.99839, 0.00593, -0.04866, -0.02863], [0.9991, 0.01207, -0.03489, -0.02097]],
    ),
    // AK-12
    LongHold::new(
        // with jackhammer, scar_h, metro_kalash
        &[363, 2274, 2262, 4501],
        ([0.09793, 0.20536, 0.17867, -0.95724], [0.07477, 0.01966, -0.28497]),
        [
            [0.63064, -0.56965, 0.49509, 0.18077],
            [0.97664, -0.10664, -0.15542, -0.10321],
            [0.9761, 0.01253, -0.10611, -0.18923],
            [0.97143, -0.00875, -0.10169, -0.21426],
            [0.82384, 0.0, 0.0, -0.56682],
            [0.96098, 0.0, 0.0, -0.2766],
            [0.85596, 0.09596, -0.08278, -0.50126],
            [0.93745, 0.0, 0.0, -0.34812],
            [0.98368, 0.0, 0.0, 0.17993],
            [0.79304, 0.10899, -0.11793, -0.58762],
            [0.96522, 0.0, 0.0, -0.26144],
            [0.99951, 0.0, 0.0, 0.03118],
            [0.7305, 0.17009, -0.22183, -0.62308],
            [0.98279, 0.0, 0.0, -0.18471],
            [0.97839, 0.0, 0.0, 0.20675],
        ],
        -0.1,
        [[0.99081, -0.04617, 0.12598, -0.01685], [0.99873, 0.0055, -0.04701, -0.0175], [0.9894, 0.02983, -0.08965, 0.11029]],
    ),
    // UMP45
    LongHold::new(
        // with metro_sammy
        &[324, 4507],
        ([0.18908, 0.12085, 0.21383, -0.95075], [0.08449, 0.04627, -0.2498]),
        [
            [0.29902, -0.53296, 0.79, -0.04936],
            [0.8386, -0.14911, -0.47035, -0.23084],
            [0.96601, 0.01437, -0.14712, -0.21207],
            [0.99068, -0.0215, -0.09978, -0.09022],
            [0.73028, 0.0, 0.0, -0.68315],
            [0.87782, 0.0, 0.0, -0.47899],
            [0.89831, 0.08798, -0.09123, -0.42068],
            [0.89028, 0.0, 0.0, -0.45542],
            [0.99798, 0.0, 0.0, 0.06359],
            [0.84021, 0.09853, -0.12681, -0.51794],
            [0.95836, 0.0, 0.0, -0.28555],
            [0.99998, 0.0, 0.0, 0.00612],
            [0.79268, 0.14549, -0.23869, -0.54177],
            [0.98405, 0.0, 0.0, -0.17789],
            [0.98219, 0.0, 0.0, 0.18788],
        ],
        -4.4,
        [[0.97966, -0.04521, 0.19346, -0.02819], [0.99845, 0.00607, -0.05108, -0.02106], [0.99909, 0.01047, -0.03097, -0.02745]],
    ),
    // Kiparis
    LongHold::new(
        &[88],
        ([0.14715, 0.0452, 0.26874, -0.95083], [0.08793, 0.05369, -0.22501]),
        [
            [0.3463, -0.4124, 0.82577, -0.16764],
            [0.69199, -0.16433, -0.64239, -0.28545],
            [0.98579, 0.00635, -0.0653, -0.15467],
            [0.96964, -0.00792, -0.10176, -0.22222],
            [0.79176, 0.0, 0.0, -0.61084],
            [0.9445, 0.0, 0.0, -0.32852],
            [0.84189, 0.09819, -0.08012, -0.52456],
            [0.91054, 0.0, 0.0, -0.41342],
            [0.99393, 0.0, 0.0, 0.11005],
            [0.82209, 0.1028, -0.12337, -0.54624],
            [0.97102, 0.0, 0.0, -0.23901],
            [0.99852, 0.0, 0.0, 0.05433],
            [0.79724, 0.14346, -0.23992, -0.53504],
            [0.98285, 0.0, 0.0, -0.18442],
            [0.97833, 0.0, 0.0, 0.20704],
        ],
        -8.9,
        [[0.95426, -0.05951, 0.26671, -0.12129], [0.98928, 0.01361, -0.11104, 0.0939], [0.99535, 0.02541, -0.07302, 0.05738]],
    ),
    // AS Val
    LongHold::new(
        &[307],
        ([0.02137, 0.145, 0.17543, -0.97352], [0.07702, 0.00845, -0.2546]),
        [
            [0.31297, -0.58992, 0.72239, -0.17944],
            [0.80745, -0.09904, -0.51496, -0.27026],
            [0.97049, 0.04295, -0.1082, -0.21119],
            [0.97557, -0.01081, -0.10149, -0.19453],
            [0.82226, 0.0, 0.0, -0.56911],
            [0.96021, 0.0, 0.0, -0.27928],
            [0.86458, 0.09451, -0.08444, -0.48625],
            [0.93788, 0.0, 0.0, -0.34696],
            [0.98015, 0.0, 0.0, 0.19828],
            [0.80366, 0.10681, -0.11991, -0.57301],
            [0.96869, 0.0, 0.0, -0.24826],
            [0.999, 0.0, 0.0, 0.0448],
            [0.80041, 0.14203, -0.24077, -0.53029],
            [0.99163, 0.0, 0.0, -0.12913],
            [0.96521, 0.0, 0.0, 0.26146],
        ],
        -6.1,
        [[0.97762, -0.0513, 0.19872, -0.04618], [0.99815, 0.00686, -0.05999, 0.0071], [0.98217, 0.03603, -0.11073, 0.14757]],
    ),
    // mosin_nagant
    LongHold::new(
        &[107],
        ([0.01073, 0.23175, 0.0893, -0.96861], [0.06255, -0.00014, -0.29312]),
        [
            [0.74406, -0.32772, 0.57419, 0.09629],
            [0.93471, -0.1811, -0.26881, -0.14578],
            [0.96519, -0.20691, 0.15619, 0.03459],
            [0.97777, -0.01199, -0.10136, -0.18318],
            [0.83179, 0.0, 0.0, -0.55509],
            [0.96481, 0.0, 0.0, -0.26296],
            [0.86695, 0.09409, -0.0849, -0.48202],
            [0.95227, 0.0, 0.0, -0.30525],
            [0.97451, 0.0, 0.0, 0.22436],
            [0.80587, 0.10635, -0.12032, -0.5699],
            [0.96866, 0.0, 0.0, -0.24839],
            [0.999, 0.0, 0.0, 0.04467],
            [0.7305, 0.17009, -0.22183, -0.62308],
            [0.98757, 0.0, 0.0, -0.15716],
            [0.97223, 0.0, 0.0, 0.23402],
        ],
        -1.3,
        [[0.97881, -0.04206, 0.19018, -0.06313], [0.99827, 0.00703, -0.05736, -0.01125], [0.99868, 0.01675, -0.04811, 0.00652]],
    ),
    // svd
    LongHold::new(
        &[63],
        ([0.02251, 0.27448, 0.19466, -0.94142], [0.0637, -0.01742, -0.2987]),
        [
            [0.6382, -0.61558, 0.44581, 0.12254],
            [0.97735, -0.20804, -0.03875, -0.00046],
            [0.917, -0.01877, -0.29735, -0.26523],
            [0.98627, -0.01748, -0.10056, -0.12985],
            [0.82535, 0.0, 0.0, -0.56462],
            [0.96172, 0.0, 0.0, -0.27404],
            [0.87016, 0.09352, -0.08553, -0.4762],
            [0.94624, 0.0, 0.0, -0.32347],
            [0.97864, 0.0, 0.0, 0.2056],
            [0.8228, 0.10264, -0.1235, -0.54518],
            [0.93987, 0.0, 0.0, -0.34152],
            [0.99861, 0.0, 0.0, -0.0528],
            [0.73307, 0.16917, -0.22253, -0.62005],
            [0.97631, 0.0, 0.0, -0.21636],
            [0.98456, 0.0, 0.0, 0.17503],
        ],
        -2.8,
        [[0.94625, -0.0666, 0.31516, 0.02905], [0.99334, 0.0, 0.0, -0.11519], [0.99831, 0.01786, -0.05415, 0.01136]],
    ),
    // m4a1
    LongHold::new(
        &[2217],
        ([0.12495, 0.23095, 0.07716, -0.96182], [0.06348, 0.02032, -0.28036]),
        [
            [0.62201, -0.58588, 0.49743, 0.1497],
            [0.97664, -0.10664, -0.15542, -0.10321],
            [0.9761, 0.01253, -0.10611, -0.18923],
            [0.97143, -0.00875, -0.10169, -0.21426],
            [0.82384, 0.0, 0.0, -0.56682],
            [0.96099, 0.0, 0.0, -0.2766],
            [0.85597, 0.09596, -0.08278, -0.50126],
            [0.93745, 0.0, 0.0, -0.34812],
            [0.98368, 0.0, 0.0, 0.17993],
            [0.79304, 0.10899, -0.11793, -0.58762],
            [0.96522, 0.0, 0.0, -0.26144],
            [0.99951, 0.0, 0.0, 0.03118],
            [0.71687, 0.17484, -0.2181, -0.63871],
            [0.98279, 0.0, 0.0, -0.18471],
            [0.97839, 0.0, 0.0, 0.20675],
        ],
        -0.1,
        [[0.99081, -0.04617, 0.12598, -0.01685], [0.99873, 0.0055, -0.04701, -0.0175], [0.9894, 0.02983, -0.08965, 0.11029]],
    ),
];

static PISTOLS: [PistolHold; 13] = [
    // TT-33
    PistolHold {
        gun: 18,
        family: Pistols::Tt33,
        forefinger: [[0.97826, -0.02295, 0.08573, -0.18744], [0.99791, 0.00354, -0.02985, -0.05718], [0.99852, 0.01658, -0.0492, 0.01613]],
    },
    // the revolver magnum
    PistolHold {
        gun: 56,
        family: Pistols::Magnum,
        forefinger: [[0.99294, -0.04355, 0.08894, -0.06534], [0.99872, 0.00436, -0.03899, -0.03179], [0.99898, 0.01362, -0.04273, 0.00534]],
    },
    // Fort-17
    PistolHold {
        gun: 64,
        family: Pistols::Tt33,
        forefinger: [[0.9893, -0.02545, 0.04531, -0.13633], [0.99316, 0.0, 0.0, -0.11675], [0.99892, 0.01464, -0.04379, 0.0055]],
    },
    // PM
    PistolHold {
        gun: 89,
        family: Pistols::Tt33,
        forefinger: [[0.97883, -0.02565, 0.10071, -0.1763], [0.99869, 0.00535, -0.04659, -0.02056], [0.99923, 0.01029, -0.0315, -0.02101]],
    },
    // APS
    PistolHold {
        gun: 126,
        family: Pistols::Tt33,
        forefinger: [[0.98979, -0.02293, 0.06238, -0.12608], [0.98854, -0.00192, 0.01628, -0.15008], [0.99647, 0.02164, -0.06446, 0.04914]],
    },
    // CZ 75
    PistolHold {
        gun: 2280,
        family: Pistols::Tt33,
        forefinger: [[0.97556, -0.02548, 0.12419, -0.17948], [0.9986, 0.00552, -0.04807, -0.02143], [0.99796, 0.01819, -0.05564, 0.02532]],
    },
    // MP-443
    PistolHold {
        gun: 2281,
        family: Pistols::Tt33,
        forefinger: [[0.97849, -0.0205, 0.11455, -0.17033], [0.99858, 0.00556, -0.04672, -0.02488], [0.99915, 0.01286, -0.03801, -0.00948]],
    },
    // Beretta 93R
    PistolHold {
        gun: 2282,
        family: Pistols::Tt33,
        forefinger: [[0.98789, -0.02127, 0.07491, -0.13417], [0.98577, -0.00288, 0.02417, -0.16631], [0.99447, 0.02548, -0.07512, 0.06889]],
    },
    // Glock 17
    PistolHold {
        gun: 2283,
        family: Pistols::Tt33,
        forefinger: [[0.98911, -0.02671, 0.03511, -0.14044], [0.99318, 0.0, 0.0, -0.11655], [0.99828, 0.01735, -0.052, 0.02075]],
    },
    // Colt M1911
    PistolHold {
        gun: 2284,
        family: Pistols::Tt33,
        forefinger: [[0.97604, -0.02067, 0.10887, -0.18726], [0.99802, 0.00391, -0.03274, -0.05349], [0.99595, 0.02314, -0.06828, 0.05366]],
    },
    // Mauser M712
    PistolHold {
        gun: 2293,
        family: Pistols::Mauser,
        forefinger: [[0.9902, -0.04721, 0.12975, -0.02076], [0.99832, 0.00557, -0.044, -0.03717], [0.99516, 0.02597, -0.07228, 0.06125]],
    },
    // the Metro Stallion
    PistolHold {
        gun: 4506,
        family: Pistols::Tt33,
        forefinger: [[0.96214, -0.02148, 0.13011, -0.23855], [0.99851, 0.00508, -0.04262, -0.03369], [0.99729, 0.02042, -0.06028, 0.03682]],
    },
    // the Metro revolver
    PistolHold {
        gun: 4508,
        family: Pistols::Magnum,
        forefinger: [[0.98747, -0.05325, 0.14856, -0.0001], [0.99764, 0.00244, -0.02206, -0.06496], [0.99903, 0.01317, -0.04176, 0.0042]],
    },
];

/// The long guns that a mission's own men are given: any other gun of a role's is exchanged for one of these
/// (the server's outfit). A row for another gun is for a player and changes nobody's kit.
const MENS_LONG_GUNS: [u16; 15] = [306, 80, 13, 222, 19, 109, 110, 124, 14, 149, 305, 363, 324, 88, 307];

/// Whether a mission's man may be given `gun`: every pistol with a hold, and the long guns of the men.
pub fn for_a_missions_man(gun: DictId) -> bool {
    match Hold::of(gun) {
        Some(Hold::Long(_)) => MENS_LONG_GUNS.contains(&gun.get()),
        Some(Hold::Pistol(_)) => true,
        None => false,
    }
}

impl Hold {
    pub fn of(gun: DictId) -> Option<Hold> {
        let long = LONG_GUNS.iter().find(|row| row.guns.contains(&gun.get()));
        long.map(Hold::Long).or_else(|| PISTOLS.iter().find(|row| row.gun == gun.get()).map(Hold::Pistol))
    }

    pub fn clips(self) -> Clips {
        match self {
            Hold::Long(_) => Clips::LongGun,
            Hold::Pistol(row) => Clips::Pistol(row.family),
        }
    }

    /// None for a pistol: the left hand hangs with his arm, where his clip has it.
    pub fn left(self) -> Option<LeftGrip> {
        let Hold::Long(row) = self else { return None };
        let (turn, place) = row.hand;
        Some(LeftGrip {
            hand: placed(turn, place),
            fingers: core::array::from_fn(|at| placed(row.fingers[at], JOINTS[at])),
            elbow: row.elbow,
        })
    }

    /// The right hand's forefinger on the side of the gun, each joint in the one before it.
    pub fn forefinger(self) -> [Affine; 3] {
        let turns = match self {
            Hold::Long(row) => &row.forefinger,
            Hold::Pistol(row) => &row.forefinger,
        };
        core::array::from_fn(|at| placed(turns[at], FOREFINGER[at]))
    }
}

impl LongHold {
    const fn new(
        guns: &'static [u16],
        hand: (Turn, [f32; 3]),
        fingers: [Turn; FINGERS],
        elbow: f32,
        forefinger: [Turn; 3],
    ) -> LongHold {
        LongHold { guns, hand, fingers, elbow, forefinger }
    }
}

/// The turn and the place as the game's transform (row vectors).
fn placed([w, x, y, z]: Turn, t: [f32; 3]) -> Affine {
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

    fn guns() -> Vec<u16> {
        let long = LONG_GUNS.iter().flat_map(|row| row.guns).copied();
        long.chain(PISTOLS.iter().map(|row| row.gun)).collect()
    }

    /// The game copies these matrices into bones as they are: one that is no turn would bend the hand's
    /// mesh. A gun in two rows would have the first one's hold and hide the other.
    #[test]
    fn every_row_is_a_hand_and_every_gun_has_one() {
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        for gun in guns() {
            let hold = Hold::of(DictId::new(gun).expect("a gun")).expect("its own row");
            let left = hold.left().into_iter().flat_map(|left| core::iter::once(left.hand).chain(left.fingers));
            for Affine { x, y, z, .. } in left.chain(hold.forefinger()) {
                for (a, b, want) in [(x, x, 1.0), (y, y, 1.0), (z, z, 1.0), (x, y, 0.0), (y, z, 0.0), (z, x, 0.0)] {
                    assert!((dot(a, b) - want).abs() < 1e-3, "{gun}: {a:?} {b:?}");
                }
            }
        }
        let mut guns = guns();
        let count = guns.len();
        guns.sort_unstable();
        guns.dedup();
        assert_eq!(guns.len(), count, "a gun has two calm holds");
    }

    /// The long guns of the dictionary.
    const LONG_GUN_NAMES: [(u16, &str); 80] = [
        (3, "ak_74m"),
        (12, "toz_122"),
        (13, "ak_74u"),
        (14, "rem_700"),
        (15, "rem_870"),
        (16, "toz_34"),
        (17, "toz_66"),
        (19, "vityaz"),
        (55, "uzi"),
        (63, "svd"),
        (77, "rpd"),
        (80, "akmn"),
        (88, "kiparis"),
        (90, "winchester_1894"),
        (106, "ppsh"),
        (107, "mosin_nagant"),
        (108, "izh_27_lancaster"),
        (109, "sks"),
        (110, "mp_153"),
        (124, "spas_12"),
        (125, "benelli_m4"),
        (149, "sv_98"),
        (216, "vepr"),
        (220, "a_545"),
        (222, "rpk"),
        (303, "a9_91"),
        (305, "vsk_94"),
        (306, "ak_74n"),
        (307, "val"),
        (308, "vss"),
        (309, "sr3m"),
        (321, "sr2m"),
        (324, "ump45"),
        (363, "ak_12"),
        (364, "ash_12"),
        (365, "vssk"),
        (366, "socom16"),
        (367, "pp2000"),
        (2211, "kedr"),
        (2212, "aek_919k"),
        (2213, "vz58"),
        (2214, "valmet"),
        (2215, "soc_vepr"),
        (2216, "fn_fnc"),
        (2217, "m4a1"),
        (2218, "hk416"),
        (2219, "msbs_carbine"),
        (2220, "mp7"),
        (2223, "kriss_vector"),
        (2224, "fn_p90"),
        (2225, "vepr_12"),
        (2227, "saiga_12"),
        (2229, "pkp_pecheneg"),
        (2230, "neostead_2"),
        (2261, "ots14"),
        (2262, "scar_h"),
        (2263, "vhs_2"),
        (2264, "fn_minimi"),
        (2270, "mp5a1"),
        (2271, "svu_a"),
        (2272, "l85a2"),
        (2273, "fort_401"),
        (2274, "jackhammer"),
        (2290, "akmsu"),
        (2291, "famas"),
        (2292, "g3sg1"),
        (2294, "ks_23m"),
        (2296, "ak74_tactical"),
        (4501, "metro_kalash"),
        (4502, "metro_bastard"),
        (4503, "metro_valve"),
        (4504, "metro_bulldog"),
        (4505, "metro_shambler"),
        (4507, "metro_sammy"),
        (4509, "metro_ashot"),
        (4510, "wpn_metro_tikhar"),
        (4511, "wpn_metro_railgun"),
        (4512, "wpn_metro_helsing"),
        (4513, "wpn_metro_flamethrower"),
        (4514, "wpn_metro_gatling"),
    ];

    /// Long guns without a row that are good as the game draws them in the calm stand: measured and looked at.
    const GOOD_AS_DRAWN: [u16; 0] = [];

    /// Long guns whose row is still to be made.
    const STILL_WITHOUT: [u16; 34] = [55, 77, 90, 106, 108, 220, 309, 321, 364, 365, 366, 367, 2211, 2212, 2214, 2216, 2218, 2224, 2227, 2229, 2230, 2261, 2272, 2273, 2290, 2296, 4503, 4504, 4505, 4510, 4511, 4512, 4513, 4514];

    #[test]
    fn every_long_gun_has_a_row_or_is_good_as_drawn() {
        for (id, name) in LONG_GUN_NAMES {
            let listed = GOOD_AS_DRAWN.contains(&id) || STILL_WITHOUT.contains(&id);
            assert!(DictId::new(id).and_then(Hold::of).is_some() != listed, "{name}: a row or a place in one list");
        }
    }

    /// The rows that players got since leave the mission's men's guns as they were.
    #[test]
    fn a_missions_man_is_given_the_guns_that_he_had() {
        let may = |id| DictId::new(id).is_some_and(for_a_missions_man);
        let long: Vec<_> = LONG_GUN_NAMES.iter().filter(|&&(id, _)| may(id)).map(|&(id, _)| id).collect();
        let mut mens = MENS_LONG_GUNS;
        mens.sort_unstable();
        assert_eq!(long, mens);
    }

    /// A man with a pistol plays the clips that are made for the game's layer on it, and has no left hand on it.
    #[test]
    fn a_pistol_is_held_in_one_hand_and_has_its_familys_clips() {
        let clips = |gun| Clips::of(DictId::new(gun));
        let [tt, magnum, mauser] = [Pistols::Tt33, Pistols::Magnum, Pistols::Mauser].map(Clips::Pistol);
        assert_eq!([clips(89), clips(56), clips(2293), clips(306)], [tt, magnum, mauser, Clips::LongGun]);
        assert_eq!(Clips::of(None), Clips::LongGun);
        for row in &PISTOLS {
            assert!(Hold::Pistol(row).left().is_none());
        }
        assert_eq!(Clips::ALL.map(Clips::index), [0, 1, 2, 3]);
    }
}
