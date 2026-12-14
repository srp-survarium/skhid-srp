use std::ops::ControlFlow;

use super::ctx::{DriveCtx, LIFT_WANTS};
use super::{Decision, guard_keys_at, lip_held, lip_ok_of, traps};

/// The lip guard and the own-trap guard over the move keys.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tactics, tuning, time, ref mut route_prog, here, ref mut decision, .. } = *ctx;
    // [lip guard] On a lip's floors the keys of this tick are played forward to a stop: a key that carries the
    // body over the rim (the walk's own diagonal, a side step, the eight-way keys of a walk that aims) is let
    // go for one that stops on the floor, unless the route drops there. Every unplanned fall of the bench was
    // off a lip (`WalkGrid::near_lip`), with the body's keys pushing it over or its glide carrying it.
    let lift_stepped = decision.keys & LIFT_WANTS == LIFT_WANTS;
    lip_held(bot, decision, time);
    // [CPU] The bench's split of the ticks' time (`bench_cpu`): timing only.
    #[cfg(test)]
    let lip_span = super::super::bench_cpu::Span::begin();
    guard_keys_at(bot, decision, me, here, tactics, tuning, time, route_prog);
    #[cfg(test)]
    lip_span.end(super::super::bench_cpu::Part::LipGuard);
    bot.keying.key_tick.after(super::super::key_sources::Stage::LipGuard, decision.keys);
    // [#2081] The own-trap guard, the last say on the move keys: no step ends within contact of a known own trap (or one it noticed)
    // unless it moves away from it (`traps::own_trap_guard`); its replacement keys pass the lip guard's test too.
    let lip_ok = lip_ok_of(me, here, tactics, tuning, decision.turn.0, route_prog);
    if let Some(keys) = traps::guard_own_traps_at(bot, decision.keys, decision.turn.0, me, here, tuning, &tactics.world.grid, lip_ok, time) {
        decision.keys = keys;
    }
    bot.keying.key_tick.after(super::super::key_sources::Stage::OwnTrap, decision.keys);
    let lift_guarded = decision.keys & LIFT_WANTS == LIFT_WANTS;
    ctx.lift.stepped = lift_stepped;
    ctx.lift.guarded = lift_guarded;
    ControlFlow::Continue(())
}
