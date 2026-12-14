use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{
    Decision, Pace, goal_is_on_landing, key, motor, slow_pace, sprint_link_pace, tick_sprint_block, traps, urgent,
};
#[cfg(test)]
use super::{search, sprint_link_counts, why};

/// The walk's pace and gait, settled before the motor: a sprint link ahead, a fight, the keys that stop a sprint.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, time, over, using, reflex_legs, trap_reacting, plan, ref mut intent, ref mut pose, .. } = *ctx;
    if plan.is_none() {
        return ControlFlow::Continue(());
    }
    // The bench's: a drive tick walked on a search's way so far.
    #[cfg(test)]
    if bot.bench.bench_on_partial && bot.routing.route.is_some() {
        search::queue::add(bot.team, search::queue::PARTIAL_TICKS, 1);
        bot.bench.bench_partial_at = Some(time);
    }
    #[cfg(test)]
    {
        bot.bench.bench_why |= if bot.routing.route.is_some() {
            bot.bench.bench_route
        } else {
            why::NONE
        };
    }
    // [sprint link] The route's next jump one only a sprint gets up, within the sprint's line-up, with the goal on its landing:
    // the play's slow pace or crouch gives way to it (`sprint_link_pace`).
    // The play's own pace only: not the reflex's legs nor the trap reaction's, nor while it aims, fires or uses. Read
    // only and uncounted: the motor advances the route's segment itself, after its own settings (`Route::progress`).
    if slow_pace(&intent)
        && !reflex_legs
        && !trap_reacting
        && !over.fire
        && !using
        && over.keys & key::AIM == 0
        && let Some((route, goal)) = bot.routing.route.as_ref()
    {
        let (s, _) = route.progress_peek(me.feet);
        let ahead = route.sprint_link_within(s, motor::SPRINT_LINE_UP_FROM_M).is_some_and(|landing| goal_is_on_landing(landing, *goal));
        #[cfg(test)]
        sprint_link_counts::count(&intent, ahead, bot.playing.assignment.as_ref().map(|a| a.kind));
        *intent = sprint_link_pace(*intent, ahead);
    }
    // The legs are final: a fight or a rush for the sprint lift (`Feel::fight_lift`),
    // and this tick's sprint-stripping keys/stance synced into `pose.sprint_block` before the motor runs.
    pose.urgent = urgent(bot, &intent, me, time);
    pose.gait = match intent.pace {
        Pace::Run => motor::Gait::Run,
        Pace::Escape(_) => motor::Gait::Escape,
        Pace::Cruise | Pace::Arrive => motor::Gait::Cruise,
        Pace::Walk | Pace::Sneak => motor::Gait::Walk,
    };
    let tight_route = traps::walks_tight(bot, me.feet);
    if pose.sprint_block.is_none()
        && let Some(block) = tick_sprint_block(over.fire, using, over.keys, &intent, tight_route)
    {
        pose.sprint_block = Some(block);
        log::trace!(
            "drive: place {} synced same-tick sprint_block={block:?} (fire={} using={} over_keys={:#x} crouch={} pace={:?} tight={})",
            bot.place,
            over.fire,
            using,
            over.keys,
            intent.crouch,
            intent.pace,
            tight_route
        );
    }
    ControlFlow::Continue(())
}
