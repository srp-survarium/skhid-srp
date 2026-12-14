//! The tick's decision: the jump test's script, or the drive of the play's intent and the reflex.

use super::super::{Bot, Decision, PlaceView, drive_tick, path, unreachable};
use super::tick::{Reckoned, TickCtx};

impl TickCtx<'_> {
    /// What the bot does this tick; the motor rests when nothing drives it.
    pub(super) fn drive(&mut self, bot: &mut Bot, time: u32, reckoned: &Reckoned) -> Decision {
        let Self { team, tuning, clock, view, .. } = *self;
        let Reckoned { estimate, me, .. } = *reckoned;
        let searching = &mut *self.searching;
        let press = &mut *self.press;
        // TEST ONLY: the jump test's keys while it stands, runs and records.
        #[cfg(feature = "jump-test")]
        let scripted = self
            .jump_test
            .as_mut()
            .and_then(|test| test.drive(bot, time, view));
        #[cfg(not(feature = "jump-test"))]
        let scripted: Option<Decision> = None;
        #[cfg(test)]
        {
            bot.bench.bench_go = None;
        }
        let tactics = self.tactics.as_ref();
        match (scripted, estimate, me, tactics) {
            (Some(scripted), ..) => {
                bot.motor.rest();
                scripted
            }
            (None, Some(at), Some(me), Some(tactics)) if clock.playing => {
                // The base pitch: `drive_tick` adds the kick.
                let me = PlaceView {
                    feet: at.feet,
                    yaw: at.yaw,
                    pitch: at.pitch,
                    velocity: at.velocity,
                    known_at: at.time,
                    ..me.clone()
                };
                {
                    #[cfg(test)]
                    path::take_last_no_route();
                    bot.reckoning.reckoned_creep = at.creep;
                    bot.reckoning.reckoned_kept = at.kept;
                    bot.reckoning.reckoned = Some((at, self.tracker.body(bot.place).map_or(1.0, |body| body.level())));
                    bot.reckoning.held_run = self.tracker.body(bot.place).map(|body| body.held_run()).unwrap_or_default();
                    // [CPU] The bench's split of the ticks' time (`bench_cpu`): timing only.
                    #[cfg(test)]
                    let drive_span = super::super::bench_cpu::Span::begin();
                    // [bot traps] A goal the drive's own search failed to reach to the end this tick goes on cool-down.
                    path::mark_ends();
                    let team_state = &mut self.teams[usize::from(team)];
                    let lanes = &mut team_state.features.lanes;
                    let decision = drive_tick(
                        bot,
                        &me,
                        view,
                        tactics,
                        tuning,
                        time,
                        searching,
                        press,
                        lanes,
                        &team_state.knowledge.orders.threat,
                    );
                    unreachable::after_drive(bot, &me, tactics, path::end_since_mark(), time);
                    #[cfg(test)]
                    drive_span.end(super::super::bench_cpu::Part::Drive);
                    #[cfg(test)]
                    if let Some(life) = bot.bench.bench_life.as_mut() {
                        life.drove(time, path::take_last_no_route());
                    }
                    decision
                }
            }
            _ => bot.motor.rest(),
        }
    }
}
