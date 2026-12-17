//! Patch 45's weapon at the bench (client_patch.md section 3.42, round 9):
//! the reload parts its 3rd-view idle parks are not drawn there.
//!
//! The lobby's held weapon plays its 3rd-view idle, which keeps a gun's
//! loose reload parts where the hand and the body hide them: the shotguns'
//! shell beside the grip, the Winchester's round at the wrist, the SKS's
//! stripper clip and rounds inside its stock (through its left face), a
//! spare magazine on the first one (the Val, SR-3M, vz. 58, A-545); the
//! VSS's spare magazine is in no clip of the VSS, so it stays where its
//! model has it, 29 cm beside the gun. Patch 45 draws the weapon alone above
//! the workbench, so they showed (a player: "the Benelli's buckshot sticks
//! out of its grip"). The Magnum's own idle hides its spare rounds by a
//! scale of 0; here the same is done to those parts at the bench alone, for
//! the frame: the hand, matches and replays are untouched.

#![forbid(unsafe_code)]

use weapon_modules::DictId;

use crate::vostok::draw::{BenchWeapon, BoneMask};
use crate::vostok::{Context, Flow, WeaponBenchOnDrawExit};

/// The SKS's clip and ten rounds: bn_oboima, bn_patron01..10.
const SKS: BoneMask = BoneMask::of(&[2, 3, 4, 5, 6, 7, 8, 13, 14, 16, 17]);

/// The guns whose idle parks a part where the bench shows it (every gun of
/// the live data posed in its 3rd-view idle, 2026-12-12): the dict id and
/// the part's bones, in the render model's bind_pose order, which every
/// body and paint of the gun shares, and every form of its part set (its
/// bare body's, the same rig).
const PARKED: [(u16, BoneMask); 14] = [
    (90, BoneMask::of(&[6])),     // winchester_1894: bn_patron
    (109, SKS),                   // sks
    (110, BoneMask::of(&[7])),    // mp_153: patron
    (124, BoneMask::of(&[7])),    // spas_12: patron
    (125, BoneMask::of(&[7])),    // benelli_m4: patron
    (220, BoneMask::of(&[5])),    // a_545: magazin1
    (307, BoneMask::of(&[8])),    // val: magazin3
    (308, BoneMask::of(&[8])),    // vss: magazin2
    (309, BoneMask::of(&[8])),    // sr3m: magazin3
    (335, BoneMask::of(&[8])),    // vss_premium: magazin2
    (336, BoneMask::of(&[8])),    // sr3m_premium: magazin3
    (2213, BoneMask::of(&[2, 3])), // vz58: patron2nd, magazin2nd
    (2246, SKS),                  // sks_premium
    (2247, SKS),                  // sks_premium_2
];

/// The parked parts of `gun`, if it has any.
pub fn parked(gun: DictId) -> Option<BoneMask> {
    PARKED.iter().find(|(id, _)| *id == gun.get()).map(|&(_, mask)| mask)
}

/// `carry.weapon`: the bench's weapon without its parked parts; a form of a
/// part set's are its gun's.
pub fn on_draw(ctx: &mut Context<'_>) -> Flow<WeaponBenchOnDrawExit> {
    if let Some(weapon) = BenchWeapon::at(ctx)
        && let Some(gun) = weapon.gun()
        && let Some(mask) = DictId::new(crate::vostok::part_sets::with(|sets| sets.base_of(gun.get()))).and_then(parked)
    {
        weapon.collapse(mask);
    }
    Flow::Continue
}

