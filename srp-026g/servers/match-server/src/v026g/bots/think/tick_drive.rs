//! The tick's decision: the jump test's script, or the drive of the play's intent and the reflex.

use super::super::drive::{DriveShared, DriveTick};
use super::super::{Bot, Decision, PlaceView, drive_tick, path, unreachable};
use super::tick::{Reckoned, TickCtx};

impl TickCtx<'_> {
    /// What the bot does this tick; the motor rests when nothing drives it.
    pub(super) fn drive(&mut self, bot: &mut Bot, time: u32, reckoned: &Reckoned) -> Decision {
        let Self { tuning, play, view, .. } = *self;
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
        bench!(bot.bench.goes(None));
        let tactics = self.tactics.as_ref();
        match (scripted, estimate, me, tactics) {
            (Some(scripted), ..) => {
                bot.motor.rest();
                scripted
            }
            // The input is for the step `time`, ahead of the poll's moment.
            (None, Some(at), Some(me), Some(tactics)) if bot.may_act(play) && !view.held_at(time) => {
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
                    bench!(path::take_last_no_route());
                    bot.reckoning.reckoned_creep = at.creep;
                    bot.reckoning.reckoned_kept = at.kept;
                    bot.reckoning.reckoned = Some((at, self.tracker.body(bot.place).map_or(1.0, |body| body.level())));
                    bot.reckoning.held_run = self.tracker.body(bot.place).map(|body| body.held_run()).unwrap_or_default();
                    // [CPU] The bench's split of the ticks' time (`bench_cpu`): timing only.
                    #[cfg(test)]
                    let drive_span = super::super::bench_cpu::Span::begin();
                    // [bot traps] A goal the drive's own search failed to reach to the end this tick goes on cool-down.
                    path::mark_ends();
                    let team_state = &mut *self.state;
                    if let Some(decision) = super::super::dog::drive(bot, &me, view, tactics, tuning, time) {
                        return decision;
                    }
                    let mut shared = DriveShared { searching, crew: team_state.crew, press, lanes: &mut team_state.features.lanes };
                    let tick = DriveTick { me: &me, tactics, tuning, time };
                    let decision = drive_tick(bot, tick, view, &mut shared, &team_state.knowledge.orders.threat);
                    unreachable::after_drive(bot, &me, tactics, path::end_since_mark(), time);
                    #[cfg(test)]
                    drive_span.end(super::super::bench_cpu::Part::Drive);
                    bench!(bot.bench.life_drove(time));
                    decision
                }
            }
            _ => bot.motor.rest(),
        }
    }
}
