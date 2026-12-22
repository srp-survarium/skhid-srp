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

use weapon_modules::{Affine, DictId};

use crate::weapon_balance::Shape;
use crate::vostok::attachments::{self, Named, WeaponId};
use crate::vostok::{Lock, Thread};

use crate::vostok::draw::{BenchWeapon, BoneMask};
use crate::vostok::{Context, Flow, WeaponBenchOnDrawExit};

/// Both cameras give us the native lobby_mouse_move deltas, in radians.
/// Turn about the vertical first, then tilt about the bench's long axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rotation {
    pub spin: f32,
    pub tilt: f32,
}

impl Rotation {
    pub const HOME: Self = Self { spin: 0., tilt: 0. };

    pub fn drag(self, yaw: f32, pitch: f32) -> Self {
        Self { spin: self.spin + yaw, tilt: (self.tilt + pitch).clamp(-1.2, 1.2) }
    }

    /// The original table's row-vector rotY(spin) * rotZ(tilt), then the
    /// turn from the classic bench to this scene's wall.
    pub fn axes(self, wall_cos: f32, wall_sin: f32) -> Affine {
        let (s, c) = ragdoll::math::sin_cos(self.spin);
        let (t, u) = ragdoll::math::sin_cos(self.tilt);
        let wall = |x: f32, y, z: f32| [x * wall_cos - z * wall_sin, y, x * wall_sin + z * wall_cos];
        Affine { x: wall(c * u, c * t, s), y: wall(-t, u, 0.), z: wall(-s * u, -s * t, c), t: [0.; 3] }
    }
}

/// The SKS's clip and ten rounds: bn_oboima, bn_patron01..10.
const SKS: BoneMask = BoneMask::of(&[2, 3, 4, 5, 6, 7, 8, 13, 14, 16, 17]);

/// The guns whose idle parks a part where the bench shows it (every gun of
/// the live data posed in its 3rd-view idle, 2026-12-12): the dict id and
/// the part's bones, in the render model's bind_pose order, which every
/// body and paint of the gun shares.
const PARKED: [(u16, BoneMask); 10] = [
    (90, BoneMask::of(&[6])),     // winchester_1894: bn_patron
    (109, SKS),                   // sks
    (110, BoneMask::of(&[7])),    // mp_153: patron
    (124, BoneMask::of(&[7])),    // spas_12: patron
    (125, BoneMask::of(&[7])),    // benelli_m4: patron
    (220, BoneMask::of(&[5])),    // a_545: magazin1
    (307, BoneMask::of(&[8])),    // val: magazin3
    (308, BoneMask::of(&[8])),    // vss: magazin2
    (309, BoneMask::of(&[8])),    // sr3m: magazin3
    (2213, BoneMask::of(&[2, 3])), // vz58: patron2nd, magazin2nd
];

/// The parked parts of `gun`, if it has any.
pub fn parked(gun: DictId) -> Option<BoneMask> {
    PARKED.iter().find(|(id, _)| *id == gun.get()).map(|&(_, mask)| mask)
}

/// The same inventory can be redrawn every frame, but a newly cooked fit must
/// replace its cached geometry even when the allocator reuses the weapon address.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Subject {
    weapon: WeaponId,
    gun: DictId,
    fit: Option<Named>,
}

static LAST: Lock<Option<(Subject, Option<Shape>)>> = Lock::new(None);

pub(crate) fn forget(thread: &Thread) {
    LAST.with(thread, |cache| *cache = None);
}

fn visible(thread: &Thread, weapon: &BenchWeapon<'_>, gun: DictId) -> Option<Shape> {
    let id = weapon.identity();
    let subject = Subject { weapon: id, gun, fit: attachments::kept(thread, id).map(|k| k.named) };
    if let Some((_, shape)) = LAST.with(thread, |cache| cache.filter(|(key, _)| *key == subject)) {
        return shape;
    }
    let shape = weapon.measure(gun);
    LAST.with(thread, |cache| *cache = Some((subject, shape)));
    shape
}

fn placed(centre: [f32; 3], pose: &Affine, mut axes: Affine, spot: [f32; 3]) -> Option<Affine> {
    axes.t = [0.; 3];
    let offset = Affine { t: centre, ..Affine::IDENTITY }.then(pose).then(&axes).t;
    axes.t = core::array::from_fn(|i| spot[i] - offset[i]);
    axes.is_finite().then_some(axes)
}

/// Apply the idle bone to the entire fitted centre, then the table's spin
/// and tilt. Only this inspection draw and the camera's matching copy move.
pub fn on_draw(ctx: &mut Context<'_>) -> Flow<WeaponBenchOnDrawExit> {
    if let Some(mut weapon) = BenchWeapon::at(ctx)
        && let Some(gun) = weapon.gun()
    {
        if let Some(shape) = visible(ctx.thread(), &weapon, gun)
            && let Some((pose, axes, spot)) = weapon.pose()
            && let Some(moved) = placed(shape.centre, &pose, axes, spot)
        {
            weapon.place(moved, shape.span());
        }
        if let Some(mask) = parked(gun) {
            weapon.collapse(mask);
        }
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_animated_centre_stays_at_the_bench_during_spin_and_tilt() {
        let spot = [4.25, 1.30, 3.05];
        let centre = [0.026, -0.02, 0.163];
        let pose = Affine::translation(-0.02, 0.04, 0.2);
        for degree in 0..360 {
            let (s, c) = ragdoll::math::sin_cos((degree as f32).to_radians());
            let spin = Affine { x: [c, 0., s], z: [-s, 0., c], ..Affine::IDENTITY };
            let tilt = Affine { y: [0., 0.8, 0.6], z: [0., -0.6, 0.8], ..Affine::IDENTITY };
            let axes = tilt.then(&spin);
            let at = placed(centre, &pose, axes, spot).unwrap();
            let p = Affine { t: centre, ..Affine::IDENTITY }.then(&pose).then(&at);
            for (here, expected) in p.t.into_iter().zip(spot) {
                assert!((here - expected).abs() < 0.00001);
            }
            assert_eq!(at.x, axes.x);
            assert_eq!(at.y, axes.y);
            assert_eq!(at.z, axes.z);
        }
    }
}
