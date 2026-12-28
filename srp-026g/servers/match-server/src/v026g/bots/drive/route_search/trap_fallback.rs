use std::ops::ControlFlow;

use super::ctx::SearchCtx;
use super::super::on_foot::links_off_foot;
use super::super::super::search::Grant;
use super::super::super::tactics::Access;
use super::super::{body_reach, route_trap_ends, stuck, traps};

/// No way with the team's own traps shut to the clearance: once more with them shut to the guard's contact only.
pub(super) fn run(ctx: &mut SearchCtx<'_>) -> ControlFlow<()> {
    let SearchCtx {
        ref mut bot, me, tactics, time, press, here, grid, side, objective, at, grant: Grant { ref mut floors, .. }, ref mut hard, ends,
        there, escaping, ref mut route, ref mut left,
        ..
    } = *ctx;
    // [#2081] No way with the team's own traps' floors shut to the clearance: once more with them shut only to the
    // guard's contact (`traps::FALLBACK_REACH_M`); its route is marked so the route check and keep_off hold it there, and
    // a search left under way carries the mark to its answer (the bench's batt s4: a carrier 2.24 m from its own trap, the
    // only way out of where it stood within 1.47 m of it, stood 140 s). The motor's guard keeps the body off the trap.
    let mut fallback = false;
    if route.is_none()
        && left.is_none()
        && !escaping
        && !there
        && !bot.features.traps.field.is_empty()
        && let Some((from, to)) = ends
    {
        let narrow = traps::fallback_field(bot, grid);
        let landings: Vec<stuck::Shut> = bot.stuck.shut_landings_from(time, me.feet, true).collect();
        let fb = route_trap_ends(traps::filter_within(bot, &narrow, landings, here), me.feet, Some(to), grid)
            .with_reach(body_reach(bot, me, time))
            .shutting_walks(bot.stuck.shut_walks(time))
            .shutting_doors(bot.walking.shut_doors.clone())
            .paying_doors(bot.walking.door_tolls.clone())
            .shutting_strenuous_links((!bot.may_leap()).then(|| links_off_foot(press, grid)))
            .biasing_failing(bot.stuck.failing_landings());
        match tactics.start_route(from, to, Access { time, side, objective }, &fb, floors) {
            Ok(Some(way)) => {
                *route = Some(way);
                fallback = true;
            }
            Ok(None) => {}
            Err(planning) => {
                *hard = fb;
                *left = Some((false, planning));
                bot.features.traps.fallback_pending = Some(at);
            }
        }
    }
    ctx.fallback = fallback;
    ControlFlow::Continue(())
}
