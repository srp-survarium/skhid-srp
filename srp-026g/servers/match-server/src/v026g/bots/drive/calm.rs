use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Bot, Decision, Pace, Vec3, key};
use super::super::alert::Time;
use super::super::plays::Then;

/// The time constant of a calm man's turns, seconds: snappy enough that alerted guards face threats cleanly.
const TURN_TIME_S: f32 = 0.24;

/// The time constant of a man whose turn takes `turn_s` seconds (none: one second), as [`TURN_TIME_S`] is for one of one second.
pub(in crate::v026g::bots) fn turn_time_s(turn_s: Option<f32>) -> f32 {
    TURN_TIME_S * turn_s.unwrap_or(1.0)
}
/// Slower than this he stands, m/s: a calm stop ends in steps too small to see.
pub(in crate::v026g) const STANDS_MPS: f32 = 0.1;

const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;

/// A calm man's legs. He goes calmly only straight ahead (docs/notes/calm_walk.md), so he comes round a corner in a curve,
/// and he lets the key go as long before his goal as he needs to stop.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, intent, goal, aim, ref mut decision, .. } = *ctx;
    let to_go = match (intent.pace, goal) {
        (Pace::Calm(_), Some(at)) => Some(intent.whole_way_m.unwrap_or_else(|| left_m(bot, me.feet, at))),
        _ => None,
    };
    bot.features.alert.has_to_go(to_go);
    // While his gesture plays he stands: a man who walks would not be seen to make it.
    let is_shown_calm = bot.reckoning.reckoned.is_some_and(|(body, _)| body.is_calm());
    if is_shown_calm && bot.features.alert.gestures.plays(Time::of_clock(view.clock)) {
        decision.keys &= !MOVES;
        bot.keying.key_tick.after(super::super::key_sources::Stage::Calm, decision.keys);
        return ControlFlow::Continue(());
    }
    let Pace::Calm(then) = intent.pace else {
        return ControlFlow::Continue(());
    };
    // Something drew his eyes from his way: he goes on as any man.
    let looks_aside = goal.is_some() && aim.is_some();
    let Some((body, _)) = bot.reckoning.reckoned.filter(|(body, _)| body.is_calm() && !looks_aside) else {
        return ControlFlow::Continue(());
    };
    let stops = then == Then::Stands && goal.is_some_and(|at| body.lets_go(left_m(bot, me.feet, at)) == Some(true));
    let asked = if stops { 0 } else { decision.keys & MOVES };
    let ahead = straight_ahead(asked, bot.keying.sent_keys & key::FORWARD != 0);
    decision.keys = decision.keys & !MOVES | ahead;
    // His body goes where he looks, and he takes his last steps after he let the key go.
    if goal.is_none() && me.speed() > STANDS_MPS {
        decision.turn.0 = 0.0;
    }
    bot.keying.key_tick.after(super::super::key_sources::Stage::Calm, decision.keys);
    ControlFlow::Continue(())
}

/// The forward key for whoever is `asked` to go anywhere, if he walks. One who stands turns to his way before he sets off.
fn straight_ahead(asked: u32, walks: bool) -> u32 {
    if asked == key::FORWARD || (walks && asked != 0) { key::FORWARD } else { 0 }
}

/// How far he has to go to his goal, metres: along his route, if he has one.
fn left_m(bot: &Bot, feet: Vec3, goal: Vec3) -> f32 {
    match &bot.routing.route {
        Some((route, _)) => route.length() - route.progress_peek(feet).0,
        None => feet.distance_xz(goal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_turns_to_his_way_before_he_sets_off_and_comes_round_a_corner_as_he_walks() {
        let aside = key::FORWARD | key::LEFT;
        for (asked, walks, goes) in [
            (key::FORWARD, false, true),
            (aside, false, false),
            (key::BACK, false, false),
            (aside, true, true),
            (key::RIGHT, true, true),
            (0, true, false),
        ] {
            assert_eq!(straight_ahead(asked, walks) == key::FORWARD, goes, "asked for {asked:#x}, walks: {walks}");
        }
    }
}
