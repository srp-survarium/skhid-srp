//! The fight's side step: which way ([`choose_step`]), its clear floor ([`side_step`]), and woven into a walk's keys ([`weave`]).

use super::super::{Vec3, key, kin};
use super::unstick_keys::unstick_step;

/// The reflex's side step is taken only with a clear walk this far that
/// side, metres (no step off a ledge or into a wall).
pub(super) const STRAFE_CLEAR_M: f32 = 1.5;

/// The move the fight's side step (`keys`, its `strafe` key woven into the
/// walk's) is tested over, [`STRAFE_CLEAR_M`] long on the ground: with `by_keys`
/// (`Tuning::aim.combat.clear_step_sees_lip`) the move the keys really make
/// ([`unstick_step`]: a weave of a walk forward or back is a diagonal, and
/// its end is not where the pure side step ends); else, or with keys that
/// cancel, the pure side step to the `strafe` side, as it was.
pub(in crate::v026g::bots) fn side_step(keys: u32, strafe: u32, yaw: f32, by_keys: bool) -> Vec3 {
    let moved = unstick_step(keys, yaw);
    if by_keys && moved != Vec3::ZERO {
        return moved;
    }
    let [sx, sz] = kin::forward(yaw + std::f32::consts::FRAC_PI_2);
    let sign = if strafe == key::LEFT { 1.0 } else { -1.0 };
    Vec3::new(sign * sx * STRAFE_CLEAR_M, 0.0, sign * sz * STRAFE_CLEAR_M)
}

/// What the fight's side step comes to this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::v026g::bots) enum Step {
    /// The reflex's side is clear: these keys.
    Own(u32),
    /// Its side is refused at a lip and the other is clear (`clear_step_slides_along`): these keys.
    Slid(u32),
    /// The keys stay as the walk or stand decided: no side step.
    Stand,
}

/// The fight's side step with its ground test `ask(keys, strafe)` (`Tactics::clear_step_for` over the move of
/// `keys`): the reflex's own side `strafe` if clear; refused with `sees_lip` on and the step its own (not
/// `away` from a teammate, which is never turned to the other side: that would step into him), the other
/// side if `slides` and clear, else [`Step::Stand`].
pub(in crate::v026g::bots) fn choose_step(
    keys: u32,
    strafe: u32,
    away: bool,
    sees_lip: bool,
    slides: bool,
    ask: impl Fn(u32, u32) -> bool,
) -> Step {
    if ask(keys, strafe) {
        return Step::Own(keys);
    }
    if !sees_lip || away || !slides {
        return Step::Stand;
    }
    let (flipped, other) = other_side(keys, strafe);
    if ask(flipped, other) {
        Step::Slid(flipped)
    } else {
        Step::Stand
    }
}

/// The side step's keys turned to the other side, and that side's key.
pub(super) fn other_side(keys: u32, strafe: u32) -> (u32, u32) {
    let other = if strafe == key::LEFT {
        key::RIGHT
    } else {
        key::LEFT
    };
    ((keys & !(key::LEFT | key::RIGHT)) | other, other)
}

/// A walk's keys with the side step `strafe` woven in: a walk straight to
/// or from where it looks (forward or back alone) goes the diagonal to that
/// side, so the walk goes on while the body weaves; a walk already to a side
/// is left as it is (it strafes already), and so is no walk.
pub(in crate::v026g::bots) fn weave(keys: u32, strafe: u32) -> Option<u32> {
    let along = keys & (key::FORWARD | key::BACK);
    let side = keys & (key::LEFT | key::RIGHT);
    (along != 0 && side == 0 && strafe != 0).then_some(keys | strafe)
}
