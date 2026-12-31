use std::ops::ControlFlow;

use super::super::pitch::LOOK_OVER_M;
use super::ctx::{DriveCtx, aim_from};
use super::{Arrival, Decision, Gates, Look, Pace, Vec3, calm, is_look_urgent, plays, press_on_meet, view_schedule};

/// Where the view goes: the reflex's aim, the play's look or use, or the course ([`view_schedule`]).
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tactics, time, intent, over, eye, .. } = *ctx;
    let aim_at = |p: Vec3| aim_from(eye, p);
    // A glance at a heard shot gives way to a play that uses something and
    // to full hands, which could not answer it (`Override::glance`), and with `glance_run_yields` to one
    // that runs somewhere (a turned view slows the legs).
    // Cache `Arrival::of(intent.go, me.feet, grid)` keyed by `intent.go` so the two later reads
    // skip recomputation whenever `intent.go` did not change.
    let cached_go = intent.go;
    let cached_arrival = Arrival::of(intent.go, me.feet, &tactics.world.grid);
    let walks = cached_arrival.goal().is_some();
    let glance_yields = over.glance && (matches!(intent.look, Look::Use(_)) || me.carried.hands_full());
    // [A227] The look along a hit marker's direction: taken with the legs going or standing, or given way.
    #[cfg(test)]
    if over.glance && bot.reflex.marker(time).is_some() {
        use super::super::reflex::hit_marks::{Mark, add};
        add(me.side, if glance_yields { Mark::LookYielded } else if walks { Mark::LookWalking } else { Mark::LookStanding });
    }
    // A use within its reach (a take of a battery, a put-in, a steal): the
    // play's view wins over the reflex's aim, and the reflex neither takes
    // the legs nor fires meanwhile. The client's use is one ray along the
    // view (`base_player::detect_usable_object`, PROVEN), so a bot that
    // kept its view on an enemy pressed use at him: in the whole-match
    // soaks the battery where the teams meet lay there all match in 6 runs
    // of 16 (its takers had a target 91 % of their time by it).
    let using = Gates::using(&intent, eye, bot.reflex.view_held());
    // [take.on_the_move, F7] The use's ray starts from the frame before (`press_on_meet`): the eye before this tick's move,
    // not `aiming_me`'s, led to where the move puts it (`lead_own`): at a walk's 3.5 m/s that is 0.175 m nearer, and a press
    // there at the reach's edge left the client's ray 1.83 m from the box.
    let pressed_on_meet = press_on_meet(bot, me, me.eye(), &intent, using, tactics, time);
    bot.motor.view.track = over.track.filter(|_| !glance_yields && !using);
    let aim = over
        .look_at
        .filter(|_| !glance_yields && !using)
        .map(|p| {
            let (yaw, pitch) = aim_at(p);
            (yaw + over.error.0, pitch + over.error.1)
        })
        .or(match intent.look {
            Look::At(p) | Look::Watch(p) => Some(aim_at(p + Vec3::new(0.0, LOOK_OVER_M, 0.0))),
            // [take.on_the_move, F7] A take's press on the move looks at its battery by the lead of this tick's eye.
            Look::Use(p) if intent.use_on_meet == Some(plays::UseOn::Battery(p)) => Some(aim_at(plays::collect::meet_aim(eye, p, tactics.use_ray_m))),
            Look::Use(p) => Some(aim_at(p)),
            Look::Path | Look::Around => None,
        });
    // The games bend a man's trunk and swing his arms after the view's pitch: a layer made for arms on a gun. One
    // whose gun is not seen looks level, wherever he turns.
    let aim = aim.map(|(yaw, pitch)| (yaw, if bot.features.alert.is_unarmed() { 0.0 } else { pitch }));
    // [A416, human-steering part D] The view schedule: a walking body's look that is no threat, no active throw and no use
    // is a glance of the humans' length, then the course (`view_schedule.rs`); a threat (a target seen, its own shot, the
    // aim key held), a pinned/active frag or smoke throw, or a use takes it at once, and a body not walking anywhere keeps any look.
    let look_urgent = is_look_urgent(using, &over, bot.reflex.target().is_some(), bot.reflex.view_held(), intent.look);
    // A man at his calm pace turns slowly, and looks where he goes.
    let calm = matches!(intent.pace, Pace::Calm(_)) && !look_urgent;
    if calm {
        bot.motor.view.turn_time = Some(calm::turn_time_s(bot.features.alert.kind().calm_turn_s.map(|turn| turn.get())));
    }
    let before = bot.walking.view;
    let ask = view_schedule::Ask {
        look: aim.is_some() && !(calm && walks),
        urgent: look_urgent,
        walking: walks,
    };
    let (looked, take) = before.step(ask, time);
    bot.walking.view = looked;
    #[cfg(test)]
    match (before, looked, take) {
        (_, view_schedule::View::Glance { .. }, view_schedule::Take::Look) if !matches!(before, view_schedule::View::Glance { .. }) => {
            view_schedule::counts::add(view_schedule::counts::BEGUN);
        }
        (view_schedule::View::Glance { .. }, view_schedule::View::Course { .. }, _) if ask.look => {
            view_schedule::counts::add(view_schedule::counts::CUT);
        }
        (_, _, view_schedule::Take::Course) if ask.look => view_schedule::counts::add(view_schedule::counts::HELD),
        _ => {}
    }
    let aim = match take {
        view_schedule::Take::Look => aim,
        view_schedule::Take::Course => {
            bot.motor.view.track = None;
            None
        }
    };
    ctx.cached_go = cached_go;
    ctx.cached_arrival = cached_arrival;
    ctx.using = using;
    ctx.pressed_on_meet = pressed_on_meet;
    ctx.aim = aim;
    ControlFlow::Continue(())
}
