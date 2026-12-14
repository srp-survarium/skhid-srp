use std::ops::ControlFlow;

use super::super::{Bots, Landed, motor, nav_log};
use super::WorldFix;

impl Bots {
    /// The route jump watched, judged from this world: down on its landing's floors, up on its top's.
    pub(super) fn fix_jumps_seen(&mut self, ctx: &mut WorldFix) -> ControlFlow<()> {
        let WorldFix { place, time, feet, .. } = *ctx;
        let Some(Some(bot)) = self.bots.get_mut(place) else {
            return ControlFlow::Break(());
        };
        let Some(feet) = feet else {
            return ControlFlow::Continue(());
        };
        let world = &ctx.world;
        bot.jump_seen(time, feet);
        // [fix-lip] A standing body this world kept at its height over no floor of its column (`body::StillKept`): once a spot.
        if let Some(kept) = self.tracker.body(place).and_then(|body| body.still_kept()) {
            let spot = (kept.feet.x.round() as i32, kept.feet.y.round() as i32, kept.feet.z.round() as i32);
            bot.logs.nav_log.push_once(nav_log::Kind::Drift, nav_log::key(("still kept", spot)), time, nav_log::still_kept_line(kept));
        }
        // [fix-lip] Down the route jump watched, judged from this world on the landing's floors ([`motor::on_landing_floor`]): the
        // log's word only.
        if let Some(world) = world.as_deref()
            && let Some(watch) = bot.jumping.jump_watch.as_mut()
            && let Some(route) = watch.route
            && watch.landed.is_none()
            && time > watch.at
            && route.landing.y - route.take_off.y < -motor::UP_M
            && motor::on_landing_floor(&world.grid, feet, route.landing, (time - watch.at) as f32 / 1_000.0)
        {
            watch.landed = Some((time, Landed::Floor { off_m: feet.distance_xz(route.landing) }));
        }
        // [A387] Up the route jump watched, judged from this world on the top's floors ([`motor::on_top`]): the log's word,
        // and the link's tries start again (the motor's tries per link for the match).
        if let Some(world) = world.as_deref()
            && let Some(watch) = bot.jumping.jump_watch.as_mut()
            && let Some(route) = watch.route
            && time > watch.at
            && motor::on_top(&world.grid, feet, route.take_off, route.landing, (time - watch.at) as f32 / 1_000.0)
        {
            watch.up.get_or_insert(time);
            bot.motor.link_up_seen(route.take_off, route.landing);
            // [unstick.link_made] No failure on the model's word: a jump given up that this world shows made is taken back
            // (its shut, its failure not told), and the match hears it made (`dead_links.rs`).
            if bot.stuck.link_made(route.take_off, route.landing) {
                log::debug!(
                    "link made: player {place} up ({:.1}, {:.1}, {:.1}) -> ({:.1}, {:.1}, {:.1}) at {time} ms: its failure taken back",
                    route.take_off.x,
                    route.take_off.y,
                    route.take_off.z,
                    route.landing.x,
                    route.landing.y,
                    route.landing.z
                );
                bot.note(
                    &mut ctx.notes,
                    time,
                    format!(
                        "a world shows it up the jump to {:?}: the jump it gave up is taken back (its shut lifted, not told failed)",
                        route.landing.to_array()
                    ),
                );
            }
        }
        ControlFlow::Continue(())
    }
}
