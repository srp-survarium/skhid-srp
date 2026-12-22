//! A tick of the habit ([`drive`]): the view, the key and the legs of the look and its press, and the calm it needs ([`trap_calm`]).

use mapdata::Vec3;

use super::super::Bot;
use super::super::match_spawns::MatchSpawns;
use super::super::tuning::TrapTuning;
use super::super::view::PlaceView;
use super::tally;
use super::aim::{STEEPEST, aim_of, client_landing, item_eye, landing, look_point};
use super::habit::{Aim, Ended, State, Tick};
use super::plan::{PASS_ENEMY_M, is_staying};
#[cfg(test)]
use super::aim::{Down, PRESS_SLACK, swept_m};
#[cfg(test)]
use super::counts::{called, placing};
#[cfg(test)]
use super::habit::{Press, Why, turn};
#[cfg(test)]
use super::super::plays::PlayKind;

/// [`trap_calm`]'s one exception: the reflex's look the trap look took the view over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum OverHeard {
    /// A glance (`reflex::Override::glance`), at a place this far off, metres.
    Glance { m: f32 },
    /// The sights-up aim at an enemy only heard or told of (`Override::heard_aim`): this far off, sensed this long ago.
    Aim { m: f32, age_ms: u32 },
}

/// The facts of a tick the trap look's calm is judged on (`drive/trap_habit.rs`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct CalmFacts<'a> {
    pub(crate) over: &'a super::super::reflex::Override,
    /// The reflex's target (a seen enemy it aims at or keeps).
    pub(crate) target: bool,
    /// A threat look this tick (`reflex::gate::THREAT`: a hit's shooter, a near shot).
    pub(crate) threat: bool,
    /// A use within its reach has the view.
    pub(crate) using: bool,
    /// The trap gate's own enemy-near check ([`enemy_near_at`]).
    pub(crate) enemy_near: bool,
    pub(crate) feet: Vec3,
    pub(crate) now: u32,
}

/// [traps.look_over_heard] Whether nothing calls the trap look away this tick, and the reflex look it took the view over if
/// any. Calm: no reflex look, no fire, no legs, no use, no target. With `look_over_heard` (ON) a glance, or the sights-up aim at
/// an enemy only heard or told of, gives way to the trap look as a glance gives way to a use (`drive/look.rs`), while the gate's
/// enemy-near check is clear (nothing seen now, nothing sensed in `enemy_quiet_s` within `sensed_near`, nothing known within
/// `enemy_near_m`); a seen target, a threat look, fire, legs or a use still win at once. Root cause (the plain bench, 8 matches,
/// 392 looks called away): the sights-up aim 294 (75 %), a glance 85 (22 %), a seen target 10, a threat look 1; the gate had
/// passed, so the plan and the reflex disagreed on "an enemy near".
pub(crate) fn trap_calm(f: CalmFacts, _t: &TrapTuning) -> (bool, Option<OverHeard>) {
    let over = f.over;
    // Defer 1 tick whenever another quick-slot key (e.g. heal consumable) is already being pressed.
    let others = !over.fire
        && over.legs.is_none()
        && !f.using
        && !f.target
        && (over.keys & crate::v026g::drive::key::QUICK_ALL) == 0;
    let Some(look) = over.look_at else {
        return (others, None);
    };
    if f.threat || f.enemy_near || !others {
        return (false, None);
    }
    let heard = match over.heard_aim {
        Some((at, sensed)) => Some(OverHeard::Aim { m: at.distance_xz(f.feet), age_ms: f.now.saturating_sub(sensed) }),
        None if over.glance => Some(OverHeard::Glance { m: look.distance_xz(f.feet) }),
        None => None,
    };
    (heard.is_some(), heard)
}

/// A tick of the body: what the habit asks of the view and the keys, if it
/// is doing anything. `calm` is false when an enemy is seen or the reflex
/// aims at one; `crouch` is the crouch the play asks of this tick's input.
#[allow(clippy::too_many_arguments, reason = "one tick of the habit, from the drive's one stage")]
pub(crate) fn drive(
    bot: &mut Bot,
    me: &PlaceView,
    now: u32,
    calm: bool,
    crouch: bool,
    t: &TrapTuning,
    mesh: Option<&mapdata::RayTree>,
    spawns: &MatchSpawns,
    over_heard: Option<OverHeard>,
) -> Option<TrapDrive> {
    let state = bot.features.traps.habit.state();
    if state == State::Idle {
        return None;
    }
    // [halt look] A walking placer halts for its look and its press, where the trap in passing is allowed: calm, no enemy known
    // within PASS_ENEMY_M (one seen is not calm), and not a bot that stays (its legs are its play's).
    let halt = halts_for_look(
        t,
        state,
        calm,
        is_staying(bot, me),
        bot.memory.tracks().iter().any(|track| track.at.distance_xz(me.feet) < PASS_ENEMY_M),
    );
    #[cfg(test)]
    if halt && let Some(c) = bot.features.traps.look_ctx.as_mut() {
        c.halted_ms += (super::super::kin::TICK_S * 1000.0) as u32;
    }
    let kit = bot.features.traps.habit.kit()?;
    // [traps.look_over_heard] The look took the view over a heard aim or a glance: one note a look.
    if let (Some(heard), State::Looking { since, .. }) = (over_heard, state)
        && bot.features.traps.over_heard_noted != Some(since)
    {
        bot.features.traps.over_heard_noted = Some(since);
        #[cfg(test)]
        called::over_heard(matches!(heard, OverHeard::Aim { .. }));
        #[cfg(test)]
        if let Some(c) = bot.features.traps.look_ctx.as_mut()
            && c.heard.is_none()
        {
            c.heard = Some(heard);
        }
        let what = match heard {
            OverHeard::Aim { m, age_ms } => format!("a sights-up aim at an enemy heard or told of {m:.1} m off, {:.1} s ago", age_ms as f32 / 1000.0),
            OverHeard::Glance { m } => format!("a glance {m:.1} m off"),
        };
        bot.features.traps.notes.push((now, format!("{}trap look took the view over {what}, no enemy near", tally::PREFIX)));
    }
    // The pose the placing is counted on: held from the press to the release.
    let crouched = match state {
        State::Down { crouched, .. } => crouched,
        _ => crouch,
    };
    let aim = aim_of(bot, me, crouched, t, mesh, spawns);
    // [A324 measure] What keeps this tick from calm, for the count of a look called away.
    #[cfg(test)]
    let why_not_calm = (!calm).then(|| called::Why::of(bot, me));
    let out = bot.features.traps.habit.tick(
        Tick {
            now,
            yaw: me.yaw,
            pitch: me.pitch,
            calm,
            crouched,
            aim,
        },
        t,
    );
    #[cfg(test)]
    if let Some(c) = bot.features.traps.look_ctx.as_mut() {
        c.last = now;
    }
    // [halt probe] (b) Counts only: at the look's first tick, the press of the body halted where it is with the view on the look
    // (the same `aim_of`, its velocity 0); and the tick the view itself comes onto the look (the time a halt holds the legs).
    #[cfg(test)]
    if let State::Looking { yaw, .. } = state
        && let Aim::Look { pitch, .. } = aim
    {
        if bot.features.traps.look_ctx.is_some_and(|c| c.halt.is_none()) {
            let halted = PlaceView { velocity: [0.0, 0.0], yaw, pitch: pitch.view(), ..me.clone() };
            let press = match aim_of(bot, &halted, crouched, t, mesh, spawns) {
                Aim::Look { press: Press::Ready, .. } => None,
                Aim::Look { press: Press::Wait(why), .. } => Some(why),
                _ => Some(Why::NoLook),
            };
            if let Some(c) = bot.features.traps.look_ctx.as_mut() {
                c.halt = Some(press);
            }
        }
        let on = turn(me.yaw, yaw).abs() <= t.tolerance_rad && (Down::of_view(me.pitch).0 - pitch.0).abs() <= PRESS_SLACK;
        if on && let Some(c) = bot.features.traps.look_ctx.as_mut() && c.turned.is_none() {
            c.turned = Some(now);
        }
    }
    if let Some(ended) = out.ended {
        bot.features.traps.habit.record(ended);
        #[cfg(test)]
        if let Some(c) = bot.features.traps.look_ctx.take() {
            placing::ended(
                &c,
                match ended {
                    Ended::Placed => "placed",
                    Ended::CalledAway => "called_away",
                    Ended::GaveUp(_) => "gave_up",
                },
            );
        }
        #[cfg(test)]
        if matches!(ended, Ended::CalledAway) {
            called::count(why_not_calm, bot.playing.assignment.as_ref().is_some_and(|a| a.kind == PlayKind::TrapSpot));
        }
        if bot.logs.tracing && !matches!(ended, Ended::Placed) {
            bot.logs.traced.push(serde_json::json!({
                "t": now, "bot": bot.place, "trap_look_ended": format!("{ended:?}"),
                "at": me.feet.to_array(),
            }));
        }
        // [A292] A look that ended without a trap: its note and count (a press is counted below, where its landing is known).
        let gave_up = match ended {
            Ended::Placed => None,
            Ended::CalledAway => Some("an enemy or a shot called it away".to_string()),
            Ended::GaveUp(Some(why)) => Some(format!("the look ran out ({})", why.name())),
            Ended::GaveUp(None) => Some("the look ran out (unjudged)".to_string()),
        };
        if let Some(why) = gave_up {
            bot.features.traps.tally.ended(ended, false);
            bot.features.traps.notes.push((
                now,
                format!("{}gave up a trap at ({:.1}, {:.1}, {:.1}): {why}", tally::PREFIX, me.feet.x, me.feet.y, me.feet.z),
            ));
        }
    }
    if let Some(planned) = out.placed {
        // The promise is where the head ray of this frame meets the floor,
        // not the spot planned before the look down and the steps taken
        // since (1.8 m off at 3 m/s); a ray too short puts nothing down.
        // With the landing rule the eye is the held pose's.
        // [fix-team trap pose] From the client's ray start, the `Item` bone ahead of the feet ([`item_eye`]).
        let eye = item_eye(me.feet, me.yaw, crouched, me.speed(), me.pitch);
        // [A324] By the client's rule: no promise where the client puts nothing, and the promise on the trap itself.
        let landed = match mesh {
            Some(mesh) => client_landing(mesh, eye, me.yaw, me.pitch, bot.features.traps.field.discs()).ok(),
            None => landing(eye, me.yaw, me.pitch, planned.y),
        };
        bot.features.traps.placed = landed.map(|at| (at, now));
        bot.features.traps.pressed_at = landed.map(|_| now);
        // [A309] The placer keeps off its fresh trap for a while (`traps.fresh_ring`).
        if let Some(at) = landed {
            bot.features.traps.fresh = Some((at, now.saturating_add(t.fresh_ring.for_ms)));
        }
        #[cfg(test)]
        if let Some(at) = landed {
            bot.features.traps.pressed = Some((at, me.velocity, now));
            // [A309] The bench's press line: where, what chose it, which way the placer walked.
            let (source, way, to_home, share) = bot.features.traps.planned_by.unwrap_or(("unknown", "unknown", 0.0, -1.0));
            eprintln!(
                "  trap press: place {} {} at ({:.1}, {:.1}) t {} source {source} way {way} home {to_home:.0} m forward {share:.2} play {:?} speed {:.1} path1s {:.2} from_feet {:.2} route {}",
                bot.place,
                bot.side,
                at.x,
                at.z,
                now,
                bot.playing.assignment.as_ref().map(|a| a.kind),
                me.speed(),
                // [A324] How near the landing lies to the body's own path over the next second (`traps.press_clear`).
                swept_m(me.feet, me.velocity, 1.0, at),
                at.distance_xz(me.feet),
                bot.routing.route.is_some()
            );
        }
        // [A292] The press: its note and count.
        bot.features.traps.tally.ended(Ended::Placed, landed.is_some());
        let text = match landed {
            Some(at) => format!(
                "{}puts a trap down at ({:.1}, {:.1}, {:.1}), {:.1} m from its feet{} (planned at ({:.1}, {:.1}, {:.1}))",
                tally::PREFIX,
                at.x,
                at.y,
                at.z,
                at.distance_xz(me.feet),
                if crouched { ", crouched" } else { "" },
                planned.x,
                planned.y,
                planned.z,
            ),
            None => format!(
                "{}pressed its trap key but the head ray met no floor (planned at ({:.1}, {:.1}, {:.1}))",
                tally::PREFIX,
                planned.x,
                planned.y,
                planned.z
            ),
        };
        bot.features.traps.notes.push((now, text));
        if bot.logs.tracing {
            bot.logs.traced.push(serde_json::json!({
                "t": now, "bot": bot.place, "trap_promise": landed.map(Vec3::to_array),
                "planned": planned.to_array(),
                "crouched": crouched, "speed": me.speed(),
                "feet_to_landing": landed.map(|at| at.distance_xz(me.feet)),
            }));
        }
    }
    // The view: the aim as angles with the landing rule (the reflex's lead of the eye would put it 0.05 rad off), else
    // the point the old habit looked at.
    let look = out.look_yaw.map(|yaw| match aim {
        Aim::Look { pitch, .. } => LookAt::Angles {
            yaw,
            pitch: pitch.view(),
        },
        Aim::Steepest | Aim::NoLook => LookAt::Point(look_point(me.eye(), yaw, STEEPEST.0)),
    });
    let legs = if halt && out.ended.is_none() {
        TrapLegs::Halt
    } else {
        TrapLegs::Walk
    };
    Some(TrapDrive {
        look,
        key: if out.key_down { kit.key } else { 0 },
        crouch: out.hold_crouch,
        legs,
    })
}

/// What the habit asks of a drive tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrapDrive {
    pub(crate) look: Option<LookAt>,
    pub(crate) key: u32,
    /// The crouch key as it was at the press, held to the release (with the landing rule).
    pub(crate) crouch: Option<bool>,
    /// What the legs do this tick.
    pub(crate) legs: TrapLegs,
}

/// What a trap's look and press ask of the legs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrapLegs {
    /// The play's walk.
    Walk,
    /// [halt look] They stay for the look and its press, the route kept (`TrapTuning::halt_look`).
    Halt,
}

impl TrapLegs {
    /// The legs stay (no walk, the reflex's own legs wait too).
    pub(crate) fn stay(self) -> bool {
        !matches!(self, Self::Walk)
    }
}

/// [halt look] Whether a placer halts this tick (`TrapTuning::halt_look`): while it looks and presses, calm, not a bot that stays
/// (its legs are its play's), and no enemy known within [`PASS_ENEMY_M`] (the trap in passing's own rule).
pub(super) fn halts_for_look(_t: &TrapTuning, state: State, calm: bool, staying: bool, enemy_near: bool) -> bool {
    matches!(state, State::Looking { .. } | State::Down { .. }) && calm && !staying && !enemy_near
}

/// Where the view is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LookAt {
    /// At a point (the habit as it was): the caller turns to it from its own eye.
    Point(Vec3),
    /// To these angles (the view's yaw and pitch): the aim itself.
    Angles { yaw: f32, pitch: f32 },
}
