//! A mission's friend and the players (`keep_apart::way`, which says what he does). Two of one side pass through each
//! other in the game, so nothing else keeps a player from standing in him, and nothing lets a player hold him up: a man
//! who stands gives way, and a man on his way goes on, round a player who stands in his line in the open and else
//! through him. The bots' own stepping apart and queueing leave the players out for him ([`walks_with_players`]).
//!
//! A calm man's legs only go straight ahead ([`super::calm`]), so the step that [`super::apart_step`] asks of them is lost:
//! a man who bears to a side is no calm man for as long as that takes (`Bots::calm_pace`), and is calm again after. Only a
//! man of a mission with something to do while nothing is wrong is asked: an ordinary match's bots have no such duty.

use std::ops::ControlFlow;

use keep_apart::way::{Does, GiveWay, Held, Man, Player, ROOM_M, Step};
use mission::words::Base;

use super::super::tactics::Tactics;
use super::ctx::DriveCtx;
use super::{Decision, MatchView, PlaceView, Vec3, key, kin, side_step, traps};
use super::super::alert::Time;
use super::super::features::{Feature, Life};
use super::super::{Bot, Duty};
use super::super::side::Part;

const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;

impl Feature for GiveWay {
    fn new_life(&mut self, _life: &Life) {
        *self = GiveWay::default();
    }
}

/// Whether this bot is a mission's man on the players' own side.
pub(super) fn walks_with_players(bot: &Bot, me: &PlaceView, view: &MatchView) -> bool {
    bot.playing.duty.is_some() && view.places.iter().any(|one| !one.bot && one.present && one.side == me.side)
}

/// Whether there is free ground [`ROOM_M`] to that side of the man, and as far on from there.
pub(super) fn open_to(bot: &Bot, me: &PlaceView, tactics: &Tactics, time: u32, objective: bool, step: Step) -> bool {
    let [fx, fz] = kin::forward(me.yaw);
    let [lx, lz] = kin::forward(me.yaw + std::f32::consts::FRAC_PI_2);
    let sign = if step == Step::Left { 1.0 } else { -1.0 };
    let aside = me.feet + Vec3::new(lx * sign, 0.0, lz * sign) * ROOM_M;
    let on = aside + Vec3::new(fx, 0.0, fz) * ROOM_M;
    let clear = |a, b| tactics.clear_step_seeing(a, b, time, bot.map_side, objective, false) && traps::step_keeps_clear(&bot.features.traps.field, a, b);
    clear(me.feet, aside) && clear(aside, on)
}

pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, time, intent, over, using, goal, ref mut decision, .. } = *ctx;
    let is_concerned = walks_with_players(bot, me, view);
    let Some(duty) = bot.playing.duty.as_ref().filter(|_| is_concerned) else {
        bot.features.give_way = GiveWay::default();
        return ControlFlow::Continue(());
    };
    let is_shown_calm = bot.reckoning.reckoned.is_some_and(|(body, _)| body.is_calm());
    let players: Vec<Player> = view.places.iter().filter(|one| is_player_of(me, one)).map(player).collect();
    let [front, left] = [me.yaw, me.yaw + std::f32::consts::FRAC_PI_2].map(kin::forward);
    let man = Man {
        at: me.feet.to_array(),
        front,
        left,
        under_way: decision.keys & MOVES != 0,
        place: goal.map(Vec3::to_array),
    };
    let held = Held {
        posed: me.seat_height_m.is_some() || duty.post().is_some_and(|post| post.seat.is_some() || post.pose.is_some_and(|pose| pose != Base::Stand)),
        paired: matches!(duty, Duty::Meet(_) | Duty::LieInWait(_)),
        errand: bot.features.alert.errand().is_some(),
        gestures: bot.features.alert.gestures.plays(Time::of_clock(view.clock)),
        busy: using || intent.hold != 0 || over.fire || over.strafe != 0 || bot.reflex.throwing_or_smoking(),
    };
    let mut state = bot.features.give_way;
    let does = state.look(view.clock, &man, held, &players, |step| open_to(bot, me, tactics, time, intent.objective, step));
    bot.features.give_way = state;
    let steps = match does {
        Does::Nothing => return ControlFlow::Continue(()),
        // While the games still have him calm his legs would not take the side.
        Does::Rounds(side) => {
            if !is_shown_calm {
                decision.keys = decision.keys & !(key::LEFT | key::RIGHT) | key_of(side);
            }
            bot.keying.key_tick.after(super::super::key_sources::Stage::Apart, decision.keys);
            return ControlFlow::Continue(());
        }
        Does::Waits => None,
        Does::Steps(steps) => Some(steps),
    };
    decision.keys &= !MOVES;
    // While the games still have him calm his legs would not take the step.
    if let Some(steps) = steps.filter(|_| !is_shown_calm) {
        let own_traps = bot.features.traps.field.clone();
        let clear = steps.iter().map(key_of).find(|&step| {
            let to = me.feet + side_step(step, step, me.yaw, true);
            tactics.clear_step_seeing(me.feet, to, time, bot.map_side, intent.objective, false)
                && traps::step_keeps_clear(&own_traps, me.feet, to)
        });
        decision.keys |= clear.unwrap_or(0);
    }
    bot.keying.key_tick.after(super::super::key_sources::Stage::Apart, decision.keys);
    ControlFlow::Continue(())
}

fn is_player_of(man: &PlaceView, one: &PlaceView) -> bool {
    !one.bot && one.present && one.alive && one.side == man.side && one.part == Part::Whole
}

fn player(one: &PlaceView) -> Player {
    Player { at: one.feet.to_array(), velocity: one.velocity }
}

fn key_of(step: Step) -> u32 {
    match step {
        Step::Left => key::LEFT,
        Step::Right => key::RIGHT,
        Step::Back => key::BACK,
        Step::Forward => key::FORWARD,
    }
}
