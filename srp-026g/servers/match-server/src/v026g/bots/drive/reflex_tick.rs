use std::ops::ControlFlow;

use super::ctx::DriveCtx;
use super::{Decision, Gates, PlaceView, Vec3, LEAD_OWN_MOST_MS, know, sights_yield};
use super::super::alert::Gun;
use super::super::control::by_gun;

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
    // Full hands never fire: in the game a new fire press drops the battery
    // (the input handler 0x2D8E73..0x2D8EC8, PROVEN), whatever its play.
    // What it carries comes with the worlds (up to 2 s after a take); the take
    // itself uses and Bring holds fire meanwhile. A play that let go of it
    // (`Intent::let_go`) may fire while the view still shows it carried.
    let may_fire = !bot.features.alert.in_scene && Gates::may_fire(&intent, me.carried.hands_full());
    bot.reflex.outer_gates(time, !may_fire, bot.jumping.jump_hold > 0);
    // [heal] The consumable is a habit of the reflex, as the reload is: the
    // key goes out at once whatever the play, which is neither taken nor
    // displaced (`plays::heal::wish`, `HealTuning::interrupt`).
    bot.reflex.set_heal(super::super::plays::heal::wish(
        bot.features.stock.pools,
        me.health,
        view.world_time,
        bot.hits.hurt.last_hit_ms,
        me.carried.hands_full(),
        &bot.features.stock.pantry,
        &tuning.heal,
        time,
    ));
    bench!(super::super::smoke::tally::set_role(bot.role.map_or(0, |role| role as usize)));
    bot.reflex.set_client_sway(bot.gear.client_sway);
    bot.reflex.set_sights_yield(sights_yield(bot, me));
    let kind = bot.features.alert.kind();
    bot.reflex.set_aim_spread(kind.aim_spread);
    bot.reflex.set_panic_bloom(kind.panic_bloom);
    let gun = bot.gun_now();
    let over = bot.reflex.tick(
        aiming_me,
        view,
        &bot.memory,
        time,
        // No shot while a jump is held (`JUMP_HOLD_MS`), nor before a man of a group has his gun up.
        may_fire && bot.jumping.jump_hold == 0 && gun == Gun::Free,
        &tuning.aim,
        bot.skill,
        &mut bot.rng,
    );
    // Who has the body: a script's keeps the reflex's legs (and, if told, its aim and trigger) from it (`control.rs`).
    // (What the reflex wished for the legs is recorded as it wished it, for a client test to read.)
    #[cfg(any(test, feature = "client-test"))]
    {
        bot.legs_seen = over.legs.map(|legs| legs.why);
    }
    let over = by_gun(gun, bot.control.filter(over));
    // A mission's man held by a short scene suppresses combat aim, fire, strafe and look overrides.
    let over = if bot.features.alert.in_scene { super::super::reflex::Override::default() } else { over };
    // A mission's man who never leaves his post: the post's rule holds his legs against the reflex too.
    let over = if bot.features.alert.keeps_to_post() { over.on_his_post() } else { over };
    if let Some(lapse) = bot.reflex.take_lapse() {
        bot.measured.sight_counts.add(lapse);
    }
    bot.motor.view.turn_time = over.turn_time_s;
    bot.motor.view.skill = bot.skill;
    let eye = aiming_me.eye();
    ctx.over = over;
    ctx.eye = eye;
    ControlFlow::Continue(())
}
