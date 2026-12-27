use std::ops::ControlFlow;

use keep_apart::way::Step;

use super::ctx::DriveCtx;
use super::{Decision, Vec3, apart, key, make_way, side_step, traps};

/// A step away from a teammate inside the body, or round a foe who lies fallen in the way.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, tuning, time, intent, over, using, tight, jump_line, ref mut decision, .. } = *ctx;
    if bot.features.alert.in_scene
        || bot.features.alert.sits.is_some()
        || matches!(
            bot.playing.duty,
            Some(crate::v026g::bots::Duty::Post(crate::v026g::bots::Post { seat: Some(_), .. }))
                | Some(crate::v026g::bots::Duty::Meet(_))
        )
    {
        ctx.stepped = false;
        return ControlFlow::Continue(());
    }
    // [spacing.apart] A teammate inside the body (no collision between teammates): a step away from him, over the ground the fight's own test finds clear. Not while the reflex
    // strafes or fires, nor while a use is held, nor with a side key already down.
    bench!(bot.bench.apart_begun());
    // Whether the side step was taken this tick (the queue's abreast order waits only where the two do not part sideways).
    let mut stepped = false;
    {
        let within_m = tuning.spacing.apart_m.get();
        // A mission's man on the players' side is not stepped apart from a player (`make_way` minds them), and from
        // a friend only where there is room: in a doorway the step would put him into the post.
        let with_players = make_way::walks_with_players(bot, me, view);
        let mate = apart::key_away(me, view, within_m, with_players);
        let is_narrow = || ![Step::Left, Step::Right].into_iter().any(|step| make_way::open_to(bot, me, tactics, time, intent.objective, step));
        let away = if mate.key == 0 {
            apart::key_round(me, view, decision.keys)
        } else if with_players && is_narrow() {
            apart::Away::NONE
        } else {
            mate
        };
        if away.key != 0 {
            let held_off = tight
                || intent.hold != 0
                || over.strafe != 0
                || over.fire
                || using
                || bot.reflex.throwing_or_smoking()
                || decision.keys & (key::LEFT | key::RIGHT) & !away.releases != 0;
            if jump_line && !held_off {
                bench!(super::motor::straight_jumps::add(super::motor::straight_jumps::Slot::ApartAdded));
            }
            if !held_off && bot.motor.steering.precise.holds_line() {
                super::super::precise::counts::add(super::super::precise::counts::Slot::Apart);
            }
            let held_off = held_off || bot.motor.steering.precise.holds_line();
            let keys = decision.keys & !away.releases | away.key;
            let full = side_step(keys, away.key, me.yaw, tactics.clear_step_sees_lip);
            let share = away.reach_m.map_or(1.0, |reach| reach / full.x.hypot(full.z));
            let to = me.feet + Vec3::new(full.x * share, full.y, full.z * share);
            // [#2081] No step apart onto an own or noticed enemy trap (`traps::step_keeps_clear`).
            let own = bot.features.traps.field.clone();
            let noticed = bot.features.traps.react.field().clone();
            let ground = !held_off && tactics.clear_step_seeing(me.feet, to, time, bot.map_side, intent.objective, false);
            let own_clear = traps::step_keeps_clear(&own, me.feet, to);
            let noticed_clear = traps::step_keeps_clear(&noticed, me.feet, to);
            if ground && !own_clear {
                traps::own_trap_note(bot, time, format!("a step apart refused: it ends nearer an own trap than {:.2} m", own.reach().max(traps::FIELD_M)));
            }
            let clear = ground && own_clear && noticed_clear;
            if clear {
                decision.keys = keys;
            }
            stepped = clear;
            bench!(super::bench_hooks::stepped_apart(
                &mut bot.bench,
                me,
                tactics,
                held_off,
                clear,
                decision.keys,
                away,
                [&own, &noticed],
                (time, bot.map_side, intent.objective),
            ));
        }
    }
    bot.keying.key_tick.after(super::super::key_sources::Stage::Apart, decision.keys);
    ctx.stepped = stepped;
    ControlFlow::Continue(())
}
