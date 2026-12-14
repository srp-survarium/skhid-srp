use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, EscapeWhy, Gates, Pace, ZoneSet, crossing, escape_legs, key, zone_way_out};
#[cfg(test)]
use super::why;

/// With no goal to walk, out of a zone that is on or about to be.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx {
        ref mut bot, ref me, view, tactics, tuning, time, here, reacts, trap, react, zone_legs_free, goal, ref mut intent,
        ref mut over,
        ..
    } = *ctx;
    // [zones] With no goal to walk (holding a spot, standing at its goal,
    // aiming still), out of a zone that is on or about to be first,
    // whatever the play: its way out is walked as the goal, the reflex
    // aiming and firing meanwhile. A goal walked to has its own way out
    // (`escaping` below). The Cologne anomaly bench, runs 4 and 6b: a bot
    // with no goal stood 5.9 s of each on span, and 27 s in a zone always on.
    let zone_set = here.map_or(ZoneSet::default(), |node| tactics.hazards.set_of(node));
    bot.stuck.zone_on(zone_set);
    let zone_out = if reacts && Gates::wants_zone_way_out(&intent, goal) {
        let body = crossing::CrossBody::of(tuning, view, me, bot.features.stock.pools, &bot.features.crossing.armour);
        zone_way_out(bot, tactics, me.feet, time, intent.objective, &body)
    } else {
        None
    };
    if zone_out.is_some()
        && Gates::runs_out(intent.pace, true, zone_legs_free)
    {
        intent.pace = Pace::Escape(EscapeWhy::Zone);
        intent.crouch = false;
        let had_aim = over.keys & key::AIM != 0;
        *over = escape_legs(EscapeWhy::Zone).of(*over);
        if had_aim && over.keys & key::AIM == 0 {
            bot.reflex.clear_aim();
        }
        // Clear any trap/react press or look injected earlier when standing in a zone about to turn on.
        if let Some(trap) = trap {
            bot.keying.press &= !trap.key;
        }
        if let Some(react) = react {
            bot.keying.press &= !react.keys;
        }
        #[cfg(test)]
        super::super::hazards::damage_zone_fixes::asked_by(bot.team, || super::super::hazards::damage_zone_fixes::count(super::super::hazards::damage_zone_fixes::Ev::RunOut));
    }
    intent.straight = Gates::straight(intent.straight, zone_out.is_some());
    let goal = goal.or(zone_out);
    #[cfg(test)]
    {
        bot.bench.bench_why = 0;
        for (on, bit) in [
            (bot.bench.bench_legs, why::LEGS),
            (zone_out.is_some(), why::ZONE_OUT),
            (intent.zone_ok, why::ZONE_OK),
            (intent.straight, why::STRAIGHT),
        ] {
            if on {
                bot.bench.bench_why |= bit;
            }
        }
    }
    ctx.zone_out = zone_out;
    ctx.goal = goal;
    ControlFlow::Continue(())
}
