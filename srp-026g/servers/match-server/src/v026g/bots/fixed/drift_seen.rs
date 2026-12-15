use std::ops::ControlFlow;

use super::super::{Bots, key, nav_drift, nav_log};
use super::WorldFix;

impl Bots {
    /// The reckoning's drift against this world, counted and told; a new life starts it again.
    pub(super) fn fix_drift_seen(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, keys, speed, before, reckoned, new_life, drift_view, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let Some(feet) = feet else {
            return ControlFlow::Continue(());
        };
        if new_life {
            bot.stuck.forget_heights();
            bot.measured.drift.new_life();
            bot.reckoning.reckon_error.new_life();
        }
        // A294: the drift of the reckoning against this world, with its likely cause.
        if let (false, Some(reckoned), Some((gap_ms, meant_m, ticks, body_m))) = (new_life, reckoned, drift_view) {
            let facts = nav_drift::Facts {
                world: feet,
                reckoned,
                gap_ms,
                dropped_m: before.map_or(0.0, |(_, from)| (from.y - feet.y).max(0.0)),
                in_jump: bot.jumping.jump_watch.is_some(),
                body_m,
                meant_m,
                moved_m: before.map(|(_, from)| from.distance_xz(feet)),
                ticks,
                crouch: keys & key::CROUCH != 0,
                sprint: keys & key::SPRINT != 0,
                speed,
                play: bot.playing.assignment.as_ref().map(|a| format!("{:?}", a.kind)),
            };
            // [S5] Its error along and across the world's own move, at a ground world (log only).
            if !facts.in_jump
                && facts.dropped_m < nav_log::FALL_M
                && let Some((along, across)) = before.and_then(|(_, from)| nav_drift::cross_track::split(from, feet, reckoned))
            {
                nav_drift::cross_track::count(along, across);
            }
            // [S5] The same error split by what the body did (its move) and by the world's age (log only).
            if let (Some((_, from)), Some(gap_ms)) = (before, facts.gap_ms) {
                let step = nav_drift::cross_track::Step {
                    from,
                    world: feet,
                    crouch: facts.crouch,
                    sprint: facts.sprint,
                    in_jump: facts.in_jump,
                    dropped_m: facts.dropped_m,
                };
                let (kind, prior) = nav_drift::cross_track::classify(bot.measured.drift.prior, &step);
                bot.measured.drift.prior = Some(prior);
                nav_drift::cross_track::count_by(kind, &step, reckoned, gap_ms, keys & key::FIRE != 0);
            }
            // [fix-lip] The lip guard's margin from the measured error.
            bot.reckoning.reckon_error.world(facts.error().0);
            if facts.drifts() {
                let cause = nav_drift::Cause::of(&facts);
                bot.measured.drift.world(Some((&facts, cause)));
                bot.logs.nav_log.push(nav_log::Kind::Drift, time, facts.line(cause));
            } else {
                bot.measured.drift.world(None);
            }
        }
        ControlFlow::Continue(())
    }
}
