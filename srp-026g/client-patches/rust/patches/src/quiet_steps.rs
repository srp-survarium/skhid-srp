//! Patch 259: quiet steps, the boots' roll 1410-1414 and the carried Rattle (docs/notes/footsteps.md,
//! "Quiet steps"). A walker whose kit and carried Rattles give quiet steps q, their sum, is heard
//! 1 - q as far: each game plays his step's point sound (step_manager::on_step, a foot's or a
//! landing's) on the line from its own listener to the step, 1 / (1 - q) times as far away. The
//! engine reads everything of a point sound's distance from its place (the gain on the spl curve, the
//! HDR loudness, the pan's low-pass: notify_listener2 0x5C438), so at any distance d the step sounds
//! as a stock one at d / (1 - q), from the same side, and falls silent at 1 - q of the curve's end.
//! Every game has every player's kit and artefacts, so every listener hears it so. The player's own
//! step in first person is a hud sound and stays as it is; the decal and particles stay at the foot.
//! Presentation only: nothing a match computes reads it.
#![forbid(unsafe_code)]

use crate::srp_modifiers::SrpModifier;
use crate::vostok::{Context, Flow, NoExit, step::StepSound};

/// How far a walker's steps carry: the share of the stock distance, 0 to 1 exclusive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach(f32);

impl Reach {
    /// A kit's quiet steps as its reach; None when its steps carry as far as the stock ones.
    pub fn of(quiet: f32) -> Option<Reach> {
        let share = 1.0 - quiet;
        (share > 0.0 && share < 1.0).then_some(Reach(share))
    }

    /// Where a step at `at` plays for a listener at `listener`: on the line between them, its
    /// distance divided by the share.
    pub fn place(self, listener: [f32; 3], at: [f32; 3]) -> [f32; 3] {
        core::array::from_fn(|axis| listener[axis] + (at[axis] - listener[axis]) / self.0)
    }
}

/// `step.sound`: a point sound of a walker with quiet steps plays farther from this game's listener.
pub fn on_step_sound(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(sound) = StepSound::at(ctx) else { return Flow::Continue };
    let reach = sound
        .walker(ctx.thread())
        .and_then(|walker| Reach::of(walker.srp_modifier(SrpModifier::QuietSteps) + walker.rattle_quiet_steps()));
    if let (Some(reach), Some((listener, at))) = (reach, sound.listener_and_point(ctx.thread())) {
        sound.sound_at(ctx, reach.place(listener, at), at);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_heard_as_a_stock_one_farther_away_on_the_same_line() {
        let reach = Reach::of(0.15).unwrap();
        let [x, y, z] = reach.place([10.0, 2.0, -4.0], [10.0, 2.0, 4.5]);
        assert_eq!((x, y), (10.0, 2.0));
        assert!((z - (-4.0 + 8.5 / 0.85)).abs() < 1e-4);
        assert_eq!(Reach::of(0.0), None, "no roll: the stock place");
        assert_eq!(Reach::of(f32::NAN), None);
    }
}
