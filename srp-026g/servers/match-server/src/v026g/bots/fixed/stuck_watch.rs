use std::ops::ControlFlow;

use super::super::{Bots, Recovery, nav_log, stuck};
use super::{OnRoute, Stop, WorldFix};

impl Bots {
    /// The stuck watch: a body that walks and does not move is stuck, and its way out is armed ([`Self::fix_unstick`]); nothing
    /// after this stage runs then.
    pub(super) fn fix_stuck_watch(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, keys, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let Some(OnRoute { feet, meant, meant_net, trying, leg_held, .. }) = ctx.on_route else {
            return ControlFlow::Break(());
        };
        // [A1b] A body let go at a walk-off's release stands still on purpose until it is down: not stuck.
        // [stuck watch] Nor one the motor lines up for a route jump (`Motor::lining_up`): it rests, turns and waits there on
        // purpose, and every hold there has the try's own deadline (`Motor::jump_key`), whose failed link is shut and told to the
        // match (`Stuck::failed_jump`). The watch's back-off dropped the route there and the planner handed back the same link
        // (the spot suite on b7463d977: 96 spots' first error a stuck back-off, 117 starts stuck at press-wait places).
        if trying || leg_held || bot.motor.letting_go() || bot.motor.lining_up() {
            bot.stuck.reset();
        } else if bot.control.reacts()
            && let Some((recovery, by_keys)) = bot.stuck.walking_in(time, feet, meant, meant_net, keys, &self.sides.tuning_of(bot.scope()).unstick)
        {
            self.fix_unstick(ctx, recovery, by_keys);
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    /// A stuck body's steps, in order: what it says, the drops it shuts, the ways out, the press. (`None` only for a place with no
    /// bot or no route, which the stages before it have ended.)
    fn fix_unstick(&mut self, ctx: &mut WorldFix, recovery: Recovery, by_keys: bool) -> Option<()> {
        let route = ctx.on_route?;
        let stop = self.fix_stuck_said(ctx, route, recovery, by_keys)?;
        self.fix_drops_shut(ctx, route)?;
        let escape = self.fix_escape_way(ctx, route, stop)?;
        let ledge = self.fix_ledge_way(ctx, route, stop, escape)?;
        let press = self.fix_hop_way(ctx, route, stop, escape, ledge)?;
        self.fix_unstick_armed(ctx, route, stop, escape, press)
    }

    /// The stop told: its note, with what held the body there as far as the bots know.
    fn fix_stuck_said(&mut self, ctx: &mut WorldFix, route: OnRoute, recovery: Recovery, by_keys: bool) -> Option<Stop> {
        let WorldFix { place, time, .. } = *ctx;
        let OnRoute { feet, gap, .. } = route;
        #[cfg(test)]
        let after_gap = gap.is_some_and(|gap| gap >= stuck::FIX_GAP_MS);
        let bot = self.bots.get_mut(place)?.as_mut()?;
        bot.jump_followed(time, Some(feet), &format!("stuck: {recovery:?}"));
        #[cfg(test)]
        bot.stuck.watch_drop(time, feet, true);
        #[cfg(test)]
        if after_gap {
            stuck::fix_gaps::count(1);
        }
        let meant_text = stuck::meant_note(by_keys, bot.stuck.meant_checked());
        let beside = self.tracker.neighbour_of(place, feet);
        let route_text = stuck::route_note(
            bot.routing.route.as_ref().map(|(route, _)| route),
            feet,
            self.tracker
                .body(place)
                .and_then(|body| body.estimate())
                .map(|at| at.yaw),
            bot.stuck.avoided(time).count(),
        );
        #[cfg(test)]
        if let Some(b) = beside.filter(|b| b.distance_m <= stuck::BESIDE_M) {
            stuck::fix_gaps::count(if b.enemy { 4 } else { 5 });
        }
        // [A388] At a lip, both bodies' word on the edge there: the grid's hold, the walker's ground and the kept controller's last
        // step (decision-neutral).
        let edge_text = self
            .tactics
            .as_ref()
            .map(|tactics| &tactics.world.grid)
            .filter(|grid| grid.locate(feet, 1.0).is_some_and(|node| grid.near_lip(node) || grid.is_lip(node)))
            .map_or(String::new(), |grid| {
                let kept = self.tracker.body(place).and_then(|body| body.estimate()).and_then(|at| at.kept);
                format!(" (at a lip, {})", nav_log::EdgeWord::at(grid, feet, kept.map(|kept| kept.airborne())))
            });
        bot.note(
            &mut ctx.notes,
            time,
            format!(
                "is stuck at {:?}: {recovery:?}{}{}{}{}{}{edge_text}{}",
                feet.to_array(),
                if by_keys {
                    " (walk keys held, the body still)"
                } else {
                    ""
                },
                meant_text,
                stuck::gap_note(gap),
                stuck::beside_note(beside),
                route_text,
                bot.stuck.hopeless_note(time, feet)
            ),
        );
        Some(Stop { recovery, by_keys, beside })
    }

    /// The drops a body held at their top shuts to its searches.
    fn fix_drops_shut(&mut self, ctx: &mut WorldFix, route: OnRoute) -> Option<()> {
        let WorldFix { place, time, .. } = *ctx;
        let OnRoute { feet, .. } = route;
        let bot = self.bots.get_mut(place)?.as_mut()?;
        // [unstick] Held at the top of a drop its route goes down (A199): the drops off where it stands are shut to its
        // searches, so the next one takes another way down, or none is left (`Stuck::hopeless`).
        if let Some(shut) = self.sides.tuning_of(bot.scope()).unstick.drop_shut
            && let Some(tactics) = self.tactics.as_ref()
            && bot.routing.route.as_ref().is_some_and(|(route, _)| route.heads_down_from(feet))
        {
            let landings = stuck::drops_off(&tactics.world.grid, feet, shut.near_m.get());
            if !landings.is_empty() {
                // The leg its route went down, for the match's dead links, where it is one of those drops: a body that stands over its
                // route, or has passed the drop, is on a walked leg.
                let taken = bot.routing.route.as_ref().and_then(|(route, _)| {
                    let points = route.points();
                    let k = route.segment();
                    Some((points.get(k)?.at, points.get(k + 1)?.at)).filter(|(_, landing)| landings.contains(landing))
                });
                bot.stuck.failed_drop(time, feet, &landings, shut.kept_ms, taken);
                bot.note(
                    &mut ctx.notes,
                    time,
                    format!(
                        "shuts {} drops off {:?} to its searches for {} s: held at their top",
                        landings.len(),
                        feet.to_array(),
                        shut.kept_ms / 1_000
                    ),
                );
            }
        }
        Some(())
    }
}
