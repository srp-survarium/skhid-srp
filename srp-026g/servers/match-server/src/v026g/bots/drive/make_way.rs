//! A mission's friend steps out of a player's way (`keep_apart::way`, which says when and to which side). Two of one side
//! pass through each other in the game, so nothing else keeps a player from standing in him.
//!
//! A calm man's legs only go straight ahead ([`super::calm`]), so the step that [`super::apart_step`] asks of them is lost:
//! a man who gives way is no calm man for as long as that takes (`Bots::calm_pace`), steps with his front where it was, and
//! is calm again after. Only a man of a mission with something to do while nothing is wrong is asked: an ordinary match's
//! bots have no such duty.

use std::ops::ControlFlow;

use keep_apart::way::{Does, GiveWay, Held, Man, Player, Step};
use mission::words::Base;

use super::ctx::DriveCtx;
use super::{Decision, PlaceView, Vec3, key, kin, side_step, traps};
use super::super::alert::Time;
use super::super::features::{Feature, Life};
use super::super::Duty;
use super::super::side::Part;

const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT;

impl Feature for GiveWay {
    fn new_life(&mut self, _life: &Life) {
        *self = GiveWay::default();
    }
}

pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, time, intent, over, using, goal, ref mut decision, .. } = *ctx;
    // Nobody but a man of a mission whose calm the step would be lost to (or who gave it up for the step): anybody else
    // is stepped apart as any bot is, and has nothing kept.
    let is_shown_calm = bot.reckoning.reckoned.is_some_and(|(body, _)| body.is_calm());
    let is_concerned = is_shown_calm || bot.features.give_way.is_on();
    let Some(duty) = bot.playing.duty.as_ref().filter(|_| is_concerned) else {
        bot.features.give_way = GiveWay::default();
        return ControlFlow::Continue(());
    };
    let players: Vec<Player> = view.places.iter().filter(|one| is_player_of(me, one)).map(player).collect();
    let [front, left] = [me.yaw, me.yaw + std::f32::consts::FRAC_PI_2].map(kin::forward);
    let man = Man {
        at: me.feet.to_array(),
        front,
        left,
        walks: me.speed() > super::calm::STANDS_MPS,
        place: goal.map(Vec3::to_array),
    };
    let held = Held {
        posed: me.seat_height_m.is_some() || duty.post().is_some_and(|post| post.seat.is_some() || post.pose.is_some_and(|pose| pose != Base::Stand)),
        paired: matches!(duty, Duty::Meet(_) | Duty::LieInWait(_)),
        errand: bot.features.alert.errand().is_some(),
        gestures: bot.features.alert.gestures.plays(Time::of_clock(view.clock)),
        busy: using || intent.hold != 0 || over.fire || over.strafe != 0 || bot.reflex.throwing_or_smoking(),
    };
    let does = bot.features.give_way.look(view.clock, &man, held, &players);
    let steps = match does {
        Does::Nothing => return ControlFlow::Continue(()),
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
