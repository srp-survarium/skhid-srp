use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, Gates, PlaceView, Vec3, LEAD_OWN_MOST_MS, know, sights_yield};

/// The reflex's tick: its eye led to this tick's move, its gates, the heal's wish, and what it wishes ([`DriveCtx::over`]).
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, view, tactics, tuning, time, intent, .. } = *ctx;
    // [S5] The mode is this tick's walk's: none until the walk sets it.
    bot.motor.steering.precise = super::super::precise::Precise::Off;
    // The reflex sees and aims from the eye where this tick's move puts it: the shot leaves from there.
    let ahead = time.saturating_sub(me.known_at).min(LEAD_OWN_MOST_MS) as f32 / 1000.0;
    let led_me = PlaceView {
        feet: me.feet + Vec3::new(me.velocity[0] * ahead, 0.0, me.velocity[1] * ahead),
        known_at: time,
        ..me.clone()
    };
    let aiming_me = &led_me;
    bot.memory
        .set_sight_window(know::SightWindow::of(&tuning.sense, &tuning.cheats));
    // [aimpoint] What of its target shows, before the reflex aims.
    bot.reflex.look_through(
        aiming_me,
        view,
        &tactics.world,
        &mut bot.memory,
        &tuning.sense,
        &tuning.smoke,
        time,
    );
    // A carrier never fires: in the game a new fire press drops the battery
    // (the input handler 0x2D8E73..0x2D8EC8, PROVEN), whatever its play.
    // `carrying` comes with the worlds (up to 2 s after a take); the take
    // itself uses and Bring holds fire meanwhile. A play that let go of it
    // (`Intent::let_go`) may fire while the view still shows it carried.
    let may_fire = Gates::may_fire(&intent, me.carrying.is_some());
    bot.reflex.outer_gates(time, !may_fire, bot.jumping.jump_hold > 0);
    // [heal] The consumable is a habit of the reflex, as the reload is: the
    // key goes out at once whatever the play, which is neither taken nor
    // displaced (`plays::heal::wish`, `HealTuning::interrupt`).
    bot.reflex.set_heal(super::super::plays::heal::wish(
        bot.features.stock.pools,
        me.health,
        view.world_time,
        bot.hits.hurt.last_hit_ms,
        me.carrying.is_some(),
        &bot.features.stock.pantry,
        &tuning.heal,
        time,
    ));
    #[cfg(test)]
    super::super::smoke::tally::set_role(bot.role.map_or(0, |role| role as usize));
    bot.reflex.set_client_sway(bot.gear.client_sway);
    bot.reflex.set_sights_yield(sights_yield(bot, me));
    let over = bot.reflex.tick(
        aiming_me,
        view,
        &bot.memory,
        time,
        // No shot while a jump is held (`JUMP_HOLD_MS`).
        may_fire && bot.jumping.jump_hold == 0,
        &tuning.aim,
        bot.skill,
        &mut bot.rng,
    );
    // Who has the body: a script's keeps the reflex's legs (and, if told, its aim and trigger) from it (`control.rs`).
    // (What the reflex wished for the legs is recorded as it wished it, for a client test to read.)
    #[cfg(any(test, feature = "client-test"))]
    let wished_legs = over.legs;
    let over = bot.control.filter(over);
    if let Some(lapse) = bot.reflex.take_lapse() {
        bot.measured.sight_counts.add(lapse);
    }
    bot.motor.view.turn_time = over.turn_time_s;
    bot.motor.view.skill = bot.skill;
    let eye = aiming_me.eye();
    #[cfg(any(test, feature = "client-test"))]
    {
        ctx.wished_legs = wished_legs;
    }
    ctx.over = over;
    ctx.eye = eye;
    ControlFlow::Continue(())
}
