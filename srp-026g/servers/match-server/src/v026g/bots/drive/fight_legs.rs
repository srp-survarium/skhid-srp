use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, Gates, Go, Pace, traps};

/// The reflex's legs, when it takes them from the play (a push, a break of sight, a re-peek).
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    #[cfg(any(test, feature = "client-test"))]
    let wished_legs = ctx.wished_legs;
    let DriveCtx { ref mut bot, over, using, trap_legs, ref mut intent, .. } = *ctx;
    #[cfg(test)]
    {
        bot.bench.bench_legs = over.legs.is_some() && !using;
    }
    #[cfg(any(test, feature = "client-test"))]
    {
        bot.bench.bench_legs_why = wished_legs.filter(|_| !using).map(|legs| legs.why);
    }
    // The bench's stand-in camper and a script keep to their spots; [A292 S4a] so does a placer just after its trap's press (the
    // reflex's own legs, a side step or a peek, would walk it onto the trap: they took 11 of 158 traps' placers in a bench).
    let held = bot.control.holds_legs() || trap_legs.stay();
    // [smoke] Standing to throw a smoke keeps the route it was planned for (`smoke.throw_keeps_route`); [halt look] so does a
    // placer halted for its look: it walks on along it after the press.
    // [#24] The fight's stand gives way to the play's walk for the objective (a take's walk and use, a press, the way into their base).
    let play = bot.playing.assignment.as_ref().map(|a| a.kind);
    let legs = over.legs.filter(|legs| !using && !held && !Gates::stand_yields(legs, &intent, play));
    let keeps_route = Gates::keeps_route(legs) || trap_legs == traps::TrapLegs::Halt;
    // [sprint link] The legs are the reflex's, not the play's (`sprint_link_pace`).
    let reflex_legs = legs.is_some();
    if let Some(legs) = legs {
        intent.go = Go::To {
            at: legs.at,
            within_m: legs.within_m,
        };
        intent.crouch = legs.crouch;
        intent.pace = if legs.run { Pace::Run } else { Pace::Walk };
        intent.objective = false;
        intent.straight = false;
    }
    ctx.held = held;
    ctx.keeps_route = keeps_route;
    ctx.reflex_legs = reflex_legs;
    ControlFlow::Continue(())
}
