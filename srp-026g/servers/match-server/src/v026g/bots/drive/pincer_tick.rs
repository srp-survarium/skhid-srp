//! A pincer's tick: its partner waited for, and the pincer ended.

use super::route_rules::RouteProgressCache;
use super::super::{Bot, MatchView, PlaceView, Tactics, Tuning, Vec3, lane_draw};

/// [pincer] Its pincer over: it goes in (alone if its teammate is not), its teammate told, a hold let go, and why on the log.
pub(super) fn end_pincer(bot: &mut Bot, lanes: &mut lane_draw::TeamLanes, time: u32, line: &str) {
    bot.features.lane.pincer_phase(super::super::pincer::Phase::In);
    lanes.share(bot.place, super::super::pincer::Shared::Gone);
    bot.reflex.release_pincer(time);
    let _ = bot.reflex.take_pincer_end();
    bot.logs.nav_log.push(super::super::nav_log::Kind::Lane, time, line.to_owned());
}

/// [pincer] After the tick: its walk's facts for a teammate's pincer (its route's metres left, whether it has a target); a
/// teammate's pairing joined (its own lane is its way); and its own pincer: on each new route its stage (the route's last point out
/// of its goal's sight, `pincer::stage_on`); on the way the breaks (its teammate gone, a hit, a fight nearer than its stage, the
/// round's end, the flank's lane dropped); at the stage the hold, or with its teammate staged both go in; holding, let go when its
/// teammate lets both go or is gone or the round is nearly over, or the hold ends itself (a hit, a fight, an enemy seen, the cap).
/// Every step on the log, and a walk that ended under way with its reason.
#[allow(clippy::too_many_arguments)]
pub(super) fn pincer_tick(
    bot: &mut Bot,
    me: &PlaceView,
    view: &MatchView,
    tactics: &Tactics,
    tuning: &Tuning,
    lanes: &mut lane_draw::TeamLanes,
    time: u32,
    route_prog: &mut RouteProgressCache,
) {
    use super::super::pincer::{self, Phase, Pincer, Shared};
    let grid = &tactics.world.grid;
    let fighting = bot.reflex.target().is_some();
    if lanes.claimed(bot.place) {
        let ahead = bot.routing.route.as_mut().map(|(route, _)| {
            let (walked, _) = route_prog.of(route, me.feet);
            lane_draw::Ahead { to_end_m: (route.length() - walked).max(0.0) }
        });
        lanes.publish(bot.place, ahead, fighting);
    }
    // Its walk ended with its pincer under way: why, for its teammate's read (its claim went with the walk: gone).
    if let Some((p, why)) = bot.features.lane.take_ended() {
        let play = bot.playing.assignment.as_ref().map(|a| (a.kind, a.reason));
        let line = format!("{} [{why:?}]", pincer::lines::walk_ended(p.mate, play));
        bot.logs.nav_log.push(super::super::nav_log::Kind::Lane, time, line);
    }
    // A teammate's flank paired with its walk: its own lane is its way in.
    if bot.features.lane.pincer().is_none()
        && let Some(goal) = bot.features.lane.held_goal()
        && let Some(q) = lanes.paired(bot.place).filter(|q| q.state == Shared::Walking)
    {
        let joined = Pincer { mate: q.mate, goal, phase: Phase::ToStage { found: None }, flank: false, since: time };
        bot.features.lane.start_pincer(joined);
        bot.logs.nav_log.push(super::super::nav_log::Kind::Lane, time, pincer::lines::joined(q.mate, goal));
    }
    let Some(p) = bot.features.lane.pincer() else {
        return;
    };
    let mate = lanes.mate_state(bot.place);
    let cap_ms = lanes.hold_cap_ms(bot.place);
    let away = tuning.spacing.lane_draw.map_or(15.0, |set| set.away_m.get());
    match p.phase {
        Phase::ToStage { found } => {
            if mate == Shared::Gone {
                end_pincer(bot, lanes, time, &pincer::lines::alone(p.mate, "its teammate gone before the stages"));
                return;
            }
            // Danger or the round's end on the way breaks it: hit since it began, a fight in its path (a target nearer than its
            // stage, or its goal before its stage is found; one at or past the stage is what the pincer is for), the round's last cap.
            let ahead_m = (me.feet - p.stage().unwrap_or(p.goal)).length();
            let near_fight = bot.reflex.target().and_then(|t| view.place(t)).is_some_and(|t| (me.feet - t.feet).length() < ahead_m);
            let broke = if bot.reflex.hit_since(p.since) {
                Some("hit")
            } else if near_fight {
                Some("a fight nearer than its stage")
            } else if view.time_left_s * 1000.0 <= cap_ms as f32 {
                Some("the round's end")
            } else if p.flank && bot.features.lane.walking() != Some(true) {
                Some("its flank lane dropped")
            } else {
                None
            };
            if let Some(why) = broke {
                end_pincer(bot, lanes, time, &pincer::lines::broke(p.mate, why));
                return;
            }
            // Its stage on a new route to its goal: the route's last point out of the goal's sight.
            let mut stage = p.stage();
            if let Some((route, planned)) = bot.routing.route.as_ref()
                && planned.distance_xz(p.goal) <= away
                && found.is_none_or(|(m, _)| (m - route.length()).abs() >= 0.01)
            {
                let len = route.length();
                let points: Vec<Vec3> = route.points().iter().map(|w| w.at).collect();
                // Off a held shooter's cover too (the lane draw's exposure, `threat::Covered`).
                let covered = |p: Vec3| bot.dangers.threat.exposed_at(grid, p);
                let on = pincer::stage_on(&points, |a, b| tactics.sees(a, b), covered);
                bot.logs.nav_log.push(super::super::nav_log::Kind::Lane, time, pincer::lines::stage(p.mate, on, len));
                if on.is_none() {
                    end_pincer(bot, lanes, time, &pincer::lines::alone(p.mate, "no stage: its route in the goal's sight or a held shooter's cover"));
                    return;
                }
                stage = on.map(|(at, _)| at);
                bot.features.lane.pincer_phase(Phase::ToStage { found: Some((len, stage)) });
            }
            if let Some(stage) = stage
                && me.feet.distance_xz(stage) <= pincer::STAGED_M
            {
                if mate == Shared::Staged {
                    // The second there: both go in now.
                    bot.features.lane.pincer_phase(Phase::In);
                    lanes.share(bot.place, Shared::Go);
                    bot.logs.nav_log.push(super::super::nav_log::Kind::Lane, time, pincer::lines::both(p.mate, stage));
                } else {
                    bot.features.lane.pincer_phase(Phase::Staged { since: time });
                    lanes.share(bot.place, Shared::Staged);
                    let look = p.goal + Vec3::new(0.0, pincer::EYE_M, 0.0);
                    bot.reflex.hold_for_pincer(stage, look, time, cap_ms);
                    bot.logs.nav_log.push(super::super::nav_log::Kind::Lane, time, pincer::lines::staged(stage));
                }
            }
        }
        Phase::Staged { .. } => {
            // Its stage under a held shooter's cover since it staged: it lets go.
            if bot.dangers.threat.exposed_at(grid, me.feet) {
                bot.reflex.release_pincer(time);
                let _ = bot.reflex.take_pincer_end();
                end_pincer(bot, lanes, time, &pincer::lines::exposed(p.mate, me.feet));
            } else if let Some((why, held)) = bot.reflex.take_pincer_end() {
                end_pincer(bot, lanes, time, &pincer::lines::ended(p.mate, why, held));
            } else if matches!(mate, Shared::Go | Shared::Gone) || view.time_left_s * 1000.0 <= cap_ms as f32 {
                bot.reflex.release_pincer(time);
                let (why, held) = bot.reflex.take_pincer_end().unwrap_or((super::super::reflex::PincerEnd::Released, 0));
                let line = format!("{} (b{} {:?})", pincer::lines::ended(p.mate, why, held), p.mate, mate);
                end_pincer(bot, lanes, time, &line);
            }
        }
        Phase::In => {}
    }
}
