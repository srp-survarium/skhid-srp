use std::ops::ControlFlow;

use super::ctx::SearchCtx;
use super::super::{end_pincer, lane_draw, plays};

/// The lane of the walk: drawn for a new one, held for one under way; its room is where the plain search keeps to.
pub(super) fn run(ctx: &mut SearchCtx<'_>) -> ControlFlow<()> {
    let SearchCtx {
        ref mut bot, me, view, tactics, tuning, time, ref mut lanes, grid, side, objective, at, aborted, shut, threat_ahead,
        needs_stand, ref mut filter, ends, there, escaping,
        ..
    } = *ctx;
    // [lane draw] The walk's lane (`lane_draw`): drawn on the regions for a new walk, or held for the walk; L2's
    // room is where the floors' search keeps to (one search either way), the plain search's when there is none. A
    // replan for danger (a held shooter's lane ahead, a zone shut ahead, a crossing given up) is the plain search.
    // Not Roam's walks (its own human-route draw), a leg of a drawn way to an objective (`Intent::way_drawn`, the humans' routes
    // too) nor a carrier's (a race home).
    // [Fable D fix 1] Only on the intent of the play given last (`Bot::intent_is_current`): never a lane, a hold or a pairing
    // for the play before's goal.
    let lane_set = tuning.spacing.lane_draw.filter(|_| {
        !view.objective().walk_is_objective(me)
            && bot.playing.assignment.as_ref().is_none_or(|a| a.kind != plays::PlayKind::Roam)
            && !bot.playing.intent.way_drawn
            && bot.intent_is_current()
    });
    // [pincer] A replan for danger ends its pincer: it goes in alone, the plain search (`pincer`).
    if (aborted || shut || threat_ahead)
        && let Some(p) = bot.features.lane.pincer().filter(|p| p.phase != super::super::super::pincer::Phase::In)
    {
        end_pincer(bot, lanes, time, &super::super::super::pincer::lines::alone(p.mate, "a replan for danger"));
    }
    let lane_plan = lane_set.map(|_| bot.features.lane.replan(at, aborted || shut || threat_ahead));
    let lane_room = match (lane_set.as_ref(), lane_plan, ends) {
        (Some(set), Some(plan), Some(ends)) if !escaping && !there && !needs_stand => {
            let start = grid.position(ends.0);
            let open = |r: u32| tactics.region_allowed_from(r, time, side, objective, start) && filter.region_open(r);
            let play = bot.playing.assignment.as_ref().map(|a| a.kind);
            let objective = bot.playing.assignment.as_ref().map(|a| {
                lanes
                    .swing_of(bot.place)
                    .filter(|obj| match obj {
                        super::super::super::pincer::Objective::Strike(_) => {
                            matches!(a.kind, plays::PlayKind::Trade | plays::PlayKind::Flank)
                        }
                        super::super::super::pincer::Objective::Push(_) => matches!(
                            a.kind,
                            plays::PlayKind::Raid | plays::PlayKind::Collect | plays::PlayKind::CoverHuman
                        ),
                        _ => false,
                    })
                    .unwrap_or_else(|| super::super::super::pincer::Objective::of(a.target, at))
            });
            let walk = lane_draw::Walk { ends, goal: at, time, open: &open, play, objective };
            match plan {
                lane_draw::Replan::Draw => lane_draw::draw(bot, me, view, tactics, tuning, set, walk, lanes),
                lane_draw::Replan::Held(Some(shut)) => {
                    let room = lane_draw::held_room(tactics, &shut, set.band.get(), &walk);
                    match &room {
                        Some(room) => bot.features.lane.capped(room.cap),
                        None => bot.features.lane.drop_lane(),
                    }
                    room
                }
                lane_draw::Replan::Held(None) => None,
            }
        }
        _ => None,
    };
    let plain_filter = lane_room.is_some().then(|| filter.clone());
    if let Some(room) = &lane_room {
        *filter = std::mem::take(filter).keeping_to(room.regions.clone(), tactics.region_lookup());
    }
    ctx.lane_room = lane_room;
    ctx.plain_filter = plain_filter;
    ControlFlow::Continue(())
}
