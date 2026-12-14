use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Arrival, Decision, Go, Pace, path};

/// Where the walk ends: off a lip, a rest stepped inward, and whether the goal is reached ([`Arrival`]).
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tactics, time, reacts, ref mut intent, ref mut over, ref mut cached_go, ref mut cached_arrival, .. } = *ctx;
    // A rest point on a lip is moved inward: the walk ends with the centre on the floor. [OB2 pit entry] Not an exact spot a
    // play walks on to (`Intent::exact_arrive_m`: collect's fetch of a zone take's entry, whose take starts there): moved, the
    // walk would end where the play's test of its spot never holds.
    if reacts
        && intent.exact_arrive_m.is_none()
        && let Go::To { at, within_m } = intent.go
        && let Some(shifted) = path::off_lip(&tactics.world.grid, at)
    {
        path::rests::count();
        intent.go = Go::To { at: shifted, within_m };
    }
    // A body at rest on a lip, wherever its rest came from, steps inward once (`rest`).
    {
        if intent.go != *cached_go {
            *cached_go = intent.go;
            *cached_arrival = Arrival::of(intent.go, me.feet, &tactics.world.grid);
        }
        let resting = over.legs.is_none()
            && over.look_at.is_none()
            && *cached_arrival == Arrival::Rests;
        if let Some(to) = bot.walking.rest.tick(time, resting, me.speed(), me.feet, &tactics.world.grid, true)
            && reacts
        {
            intent.go = Go::To { at: to, within_m: super::super::rest::STEP_ARRIVE_M };
            intent.straight = false;
        }
    }
    #[cfg(test)]
    {
        bot.bench.bench_go = Some(intent.go);
    }
    if intent.go != *cached_go {
        *cached_arrival = Arrival::of(intent.go, me.feet, &tactics.world.grid);
    }
    let arrival = *cached_arrival;
    if let Arrival::UpTo { at, rise } = arrival {
        let line = super::super::nav_log::arrival_up_line(at, rise, me.feet);
        bot.logs.nav_log.push_once(super::super::nav_log::Kind::Arrival, super::super::nav_log::key(("arrival up", at.x.to_bits(), at.y.to_bits(), at.z.to_bits())), time, line);
    }
    if let Arrival::DownTo { at, drop } = arrival {
        let line = super::super::nav_log::arrival_down_line(at, drop, me.feet);
        bot.logs.nav_log.push_once(super::super::nav_log::Kind::Arrival, super::super::nav_log::key(("arrival down", at.x.to_bits(), at.y.to_bits(), at.z.to_bits())), time, line);
    }
    let goal = arrival.goal();
    // [K1] In a held shooter's lane on its way somewhere, a bot that was to
    // walk runs: it crosses fast and keeps its task (the owner, 2026-10-26:
    // "bots should still continue accomplish their tasks"). Not in a fight
    // (the reflex's legs), not crouched.
    if reacts
        && goal.is_some()
        && over.legs.is_none()
        && intent.pace == Pace::Walk
        && !intent.crouch
        && !bot.dangers.sprint_threat.is_empty()
        && bot.dangers.sprint_threat.exposed_at(&tactics.world.grid, me.feet)
    {
        intent.pace = Pace::Run;
    }
    ctx.goal = goal;
    ControlFlow::Continue(())
}
