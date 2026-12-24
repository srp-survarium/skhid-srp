use std::ops::ControlFlow;

use mapdata::WalkGrid;

use super::super::path::{self, WalkOffRelease};
use super::super::route_end::RouteEnd;
use super::super::tuning::DropShut;
use super::super::{Bot, NoteKind, nav_log, stuck};
use super::ctx::DriveCtx;
use super::Decision;

/// A drop that caught the body on the way down, given up as one it is held at the top of (`unstick.drop_shut`): the drops off its
/// take-off are shut to the body's searches and the match hears of it. A route over it ends, so the next search goes another way.
fn fail_drop(bot: &mut Bot, grid: &WalkGrid, shut: DropShut, drop: WalkOffRelease, time: u32) {
    let drops = stuck::drop_links_off(grid, drop.take_off, shut.near_m.get());
    let line = format!(
        "shuts {} drops off {:?} to its searches for {} s: caught on the way down to {:?}",
        drops.len(),
        drop.take_off.to_array(),
        shut.kept_ms / 1_000,
        drop.landing.to_array()
    );
    bot.stuck.caught_on_drop(time, (drop.take_off, drop.landing), drops, shut.kept_ms);
    bot.logs.nav_log.push_as(nav_log::Kind::WalkOff, time, line, NoteKind::Decision);
    if bot.routing.route.as_ref().is_some_and(|(route, _)| route.points().iter().any(|point| point.at == drop.landing)) {
        bot.end_route(RouteEnd::NoProgress, time);
        path::no_route(bot.side, path::NoRoute::Ended);
    }
}

/// The tick's keys as the motor made them, noted for the key trail.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, tactics, tuning, time, decision, .. } = *ctx;
    // [A1b] A walk-off at release that ended: drain outside `Some((route, _))` so completion lines off-route are never dropped.
    if let Some(line) = bot.motor.take_walk_off_line() {
        bot.logs.nav_log.push(nav_log::Kind::WalkOff, time, line);
    }
    if let Some(drop) = bot.motor.take_failed_drop()
        && let Some(shut) = tuning.unstick.drop_shut
    {
        fail_drop(bot, &tactics.world.grid, shut, drop, time);
    }
    bench!(bot.bench.motor_gave(decision.keys));
    // [keys] The tick's keys as the motor made them (`key_sources`).
    bot.keying.key_tick.begin(if bot.motor.picked() { super::super::key_sources::Stage::MotorPick } else { super::super::key_sources::Stage::MotorOther }, decision.keys);
    // [F5] With the motor's steering of the tick, for the key-chatter records (decides nothing).
    bot.keying.key_tick.steered(bot.motor.steer());
    ControlFlow::Continue(())
}

#[cfg(test)]
mod tests {
    use mapdata::Vec3;

    use super::super::super::path::{DropLine, LetGo, Route, Waypoint};
    use super::super::super::side::Side;
    use super::super::super::trap_know::tests::lip_drop;
    use super::super::super::tuning::Tuning;
    use super::*;

    /// A drop that failed is shut to the body's searches with those beside it and told to the match, and the route over it ends; another
    /// route goes on.
    #[test]
    fn a_failed_drop_is_shut_and_its_route_ends() {
        let (grid, from, to) = lip_drop();
        let (take_off, landing) = (grid.position(from), grid.position(to));
        let drop = WalkOffRelease { take_off, landing, let_go: LetGo::Standing, crouched: false, line: DropLine::ToLanding };
        let tuning = Tuning::default();
        let shut = tuning.unstick.drop_shut.expect("on by default");
        let point = |at: Vec3| Waypoint { at, node: 0, jump: None, low: false };
        for (end, goes_on) in [(landing, false), (Vec3::new(1.0, 4.0, 1.0), true)] {
            let mut bot = Bot::new(1, 0, Side::FIRST, None, &tuning);
            bot.routing.route = Some((Route::new(vec![point(take_off), point(end)]), end));
            fail_drop(&mut bot, &grid, shut, drop, 10_000);
            assert!(bot.stuck.shut_walks(10_000).is_some_and(|shut| shut.shut_walk_is(from, to)));
            let told: Vec<_> = bot.stuck.tell_failed_links().iter().map(|link| (link.take_off, link.landing)).collect();
            assert_eq!(told, [(take_off, landing)]);
            assert_eq!(bot.routing.route.is_some(), goes_on);
        }
    }
}
