//! A route jump's tick: when it is pressed ([`jumping`]), the flyer its press is tried on ([`PressFlyer`]), how it came out once the body
//! lands ([`JumpWatch`]), and the take-off near the feet.

use super::super::{Bot, RoutePress, Vec3, body, key, kin, motor};

/// [T2b] The bench's counts of the failed route jumps whose route ended on the landing: the goal on it too (given up as no way), and
/// the goal elsewhere (a route ending short of its goal; T2 gave those goals up before T2b).
#[cfg(test)]
pub mod failed_landing_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub fn end_on_landing(goal_on_landing: bool) {
        COUNTS[usize::from(!goal_on_landing)].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 2] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [N1b] The bench's counts of N1's holds (all matches of the run): the holds begun (the reckoning in its own flight), the ticks
/// held, and the ticks a search went ahead with only the kept controller reading the body in the air (N1 held those before).
#[cfg(test)]
pub mod in_flight_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    /// A hold begun.
    pub fn hold() {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
    }

    /// A tick held.
    pub fn held_tick() {
        COUNTS[1].fetch_add(1, Ordering::Relaxed);
    }

    /// A tick searched with only the kept controller airborne.
    pub fn kept_only() {
        COUNTS[2].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// A jump pressed while the weapon fired lately is held this long, ms,
/// with the trigger let go: the weapon takes a jump only idle, reloading or
/// chambering a round (`weapon_core::can_jump` 0x2E3A70: states 3, 4 and
/// 6; `jump_predicate` 0x2FBDC0 asks it before the jump key), never while
/// it fires (5), shows or hides (1, 2). Aiming is no state: it does not
/// stop a jump. PROVEN in the code; `docs/notes/player_bots_stuck.md` §6.
pub(in crate::v026g::bots) const JUMP_HOLD_MS: u32 = 300;

/// What followed a jump is traced this long after it at most, ms.
pub(super) const JUMP_WATCH_MS: u32 = 3_000;

/// [press forecast] The motor's body model for a route jump's press (`motor::PressFlyer`): the bot's reckoned body, the grid with
/// the client's walker, and the match's (`body::PressMatch`): the poll's one forecast and the links learned.
pub(super) struct PressFlyer<'a> {
    pub(super) body: Option<body::Estimate>,
    pub(super) world: Option<body::PressWorld<'a>>,
    pub(super) press: &'a mut body::PressMatch,
}

impl motor::PressFlyer for PressFlyer<'_> {
    fn ready(&self) -> bool {
        self.body.is_some() && self.world.is_some()
    }

    fn has_token(&self) -> bool {
        self.press.token.available()
    }

    fn body(&self) -> Option<body::Estimate> {
        self.body
    }

    fn chain(&mut self, from: &body::Estimate, keys: u32, ticks: u32) -> Option<Vec<body::Estimate>> {
        let world = self.world?;
        self.press.token.take().then(|| body::press_chain(from, keys, ticks, &world))
    }

    fn learned(&self, take_off: mapdata::Vec3, landing: mapdata::Vec3, cap: f32) -> body::LinkLearned {
        self.press.learned.get(take_off, landing, cap)
    }

    fn learn(&mut self, take_off: mapdata::Vec3, landing: mapdata::Vec3, cap: f32, learn: &mut dyn FnMut(&mut body::LinkLearned)) {
        self.press.learned.learn(take_off, landing, cap, learn);
    }

    fn fly(&mut self, from: &body::Estimate, plan: &body::PressPlan) -> Option<body::PressOutcome> {
        let world = self.world?;
        self.press.token.take().then(|| body::press_forecast(from, plan, &world))
    }

    fn tap(&mut self, from: &body::Estimate, keys: u32, held: u32) -> Option<body::Estimate> {
        let world = self.world?;
        self.press.token.take().then(|| body::press_tap(from, keys, held, &world))
    }
}

/// A jump watched for its trace: why, when and from where; for a jump of
/// the route its take-off and landing, which try it was, and the first
/// world's tick that showed the body up it, and the first that showed its
/// feet on the landing (A293: the log's word for a jump down).
#[derive(Clone, Copy, Debug)]
pub(in crate::v026g::bots) struct JumpWatch {
    pub(in crate::v026g::bots) by: &'static str,
    pub(in crate::v026g::bots) at: u32,
    pub(in crate::v026g::bots) from: Vec3,
    pub(in crate::v026g::bots) route: Option<RoutePress>,
    pub(in crate::v026g::bots) up: Option<u32>,
    /// [body physics] The first tick the bot's own reckoned body stood up the route jump on the ground ([`Bot::jump_reckoned`]).
    pub(in crate::v026g::bots) up_reckoned: Option<u32>,
    pub(in crate::v026g::bots) landed: Option<(u32, Landed)>,
    /// [jump start] The reckoned move of the step ending a tick before the press (m/s; player+334h when the jump state starts), once
    /// the bot's reckoned feet at the two ticks before the press are known ([`Bot::jump_reckoned`]): the log's line says it.
    pub(in crate::v026g::bots) start: Option<f32>,
}

/// [fix-lip] How a world showed a route jump down's feet on its landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::v026g::bots) enum Landed {
    /// Within `motor::UP_NEAR_M` of the landing ([`motor::on_landing`]).
    Near,
    /// On the landing's floor this far (m, flat) from it ([`motor::on_landing_floor`]).
    Floor { off_m: f32 },
    /// Seen on the landing by the reckoned body only (O(1) [`motor::on_landing`]).
    Reckoned,
}

impl Bot {
    /// The trace line of what followed the jump watched, if any (`then`, at
    /// `time`, the feet then if known); the watch ends.
    pub(in crate::v026g::bots) fn jump_followed(&mut self, time: u32, feet: Option<Vec3>, then: &str) {
        let Some(watch) = self.jumping.jump_watch.take() else {
            return;
        };
        if let Some(route) = watch.route {
            // [body physics] Up by a world, or by the bot's own reckoned body on the ground: the worlds come seconds apart, and a body
            // that landed up and walked on before the next one was never seen up by a world.
            let up = watch.up.is_some() || watch.up_reckoned.is_some();
            let outcome = super::super::nav_log::JumpOutcome::of(route.landing.y - route.take_off.y, up, watch.landed.is_some(), then);
            let line = super::super::nav_log::jump_line(outcome, route.take_off, route.landing, route.tries, time.saturating_sub(watch.at), then);
            // [A386 R83/R94] An aimed press says its aim, so each is seen made or not.
            let line = if route.aim.is_straight() {
                line
            } else {
                format!("{line}, aimed: side {:+.2} m, turn {:+.2} rad", route.aim.side_m(), route.aim.turn_rad())
            };
            // [F3] A jump that missed its landing says the body at its press against the stored window (decides nothing).
            let line = if outcome.missed() { format!("{line}; {}", route.state.text()) } else { line };
            // [body physics] A jump seen up by the reckoning and by no world says so.
            let line = match (outcome, watch.up, watch.up_reckoned) {
                (super::super::nav_log::JumpOutcome::Up, None, Some(at)) => {
                    format!("{line}; up by the reckoning only, {} ms after the press", at.saturating_sub(watch.at))
                }
                _ => line,
            };
            // [jump start] The speed the jump's kind was read from: the reckoned step ending a tick before the press.
            let line = match watch.start {
                Some(v) => format!("{line}; jump start {v:.2} m/s (the reckoned step ending at {})", watch.at.saturating_sub(survarium::v026g::match_msgs::TICK_MS)),
                None => line,
            };
            // [fix-lip] A jump down seen only on its landing's floor says so.
            let line = match watch.landed {
                Some((_, Landed::Floor { off_m })) => format!("{line}; seen on the landing's floor {off_m:.1} m from it"),
                Some((at, Landed::Reckoned)) => {
                    format!("{line}; down by the reckoning only, {} ms after the press", at.saturating_sub(watch.at))
                }
                _ => line,
            };
            self.logs.nav_log.push(super::super::nav_log::Kind::Jump, time, line);
        }
        if self.logs.tracing {
            let mut line = serde_json::json!({
                "t": time, "bot": self.place, "jumped": watch.by,
                "after_ms": time.saturating_sub(watch.at), "then": then,
                "moved_m": feet.map(|f| f.distance_xz(watch.from)),
                "rose_m": feet.map(|f| f.y - watch.from.y),
            });
            if let Some(route) = watch.route {
                line["try"] = route.tries.into();
                line["up_ms"] = watch.up.map(|up| up.saturating_sub(watch.at)).into();
                line["up_reckoned_ms"] = watch.up_reckoned.map(|up| up.saturating_sub(watch.at)).into();
            }
            self.logs.traced.push(line);
        }
    }

    /// [body physics] The bot's own reckoned body at `feet` at `time`, on the ground or not: up the route jump watched, if it stands
    /// up it on the ground ([`body::is_up`]). The log's word only.
    pub(in crate::v026g::bots) fn jump_reckoned(&mut self, time: u32, feet: Vec3, on_ground: bool) {
        // [jump start] The reckoned feet of the last ticks, for the press's start speed (decision-neutral).
        self.reckoning.reckoned_recent.rotate_right(1);
        self.reckoning.reckoned_recent[0] = Some((time, feet));
        if let Some(watch) = self.jumping.jump_watch.as_mut()
            && watch.route.is_some()
            && watch.start.is_none()
        {
            let at = |t: u32| self.reckoning.reckoned_recent.iter().flatten().find(|r| r.0 == t).map(|r| r.1);
            let (one, two) = (watch.at.saturating_sub(survarium::v026g::match_msgs::TICK_MS), watch.at.saturating_sub(2 * survarium::v026g::match_msgs::TICK_MS));
            if let (Some(a), Some(b)) = (at(one), at(two)) {
                watch.start = Some(a.distance_xz(b) / super::super::kin::TICK_S);
            }
        }
        if let Some(watch) = self.jumping.jump_watch.as_mut()
            && let Some(route) = watch.route
            && time > watch.at
            && on_ground
        {
            if watch.up_reckoned.is_none() && body::is_up(feet, route.take_off, route.landing) {
                watch.up_reckoned = Some(time);
            }
            if route.landing.y < route.take_off.y
                && watch.landed.is_none()
                && motor::on_landing(feet, route.landing)
            {
                watch.landed = Some((time, Landed::Reckoned));
            }
        }
    }

    /// A world of `time` showed the body at `feet`: up the route jump
    /// watched, if it is ([`body::is_up`]), and on its landing, if it is
    /// ([`motor::on_landing`], for the log only).
    pub(in crate::v026g::bots) fn jump_seen(&mut self, time: u32, feet: Vec3) {
        if let Some(watch) = self.jumping.jump_watch.as_mut()
            && let Some(route) = watch.route
            && time > watch.at
        {
            if watch.up.is_none() && body::is_up(feet, route.take_off, route.landing) {
                watch.up = Some(time);
            }
            if matches!(watch.landed, None | Some((_, Landed::Reckoned)))
                && motor::on_landing(feet, route.landing)
            {
                watch.landed = Some((time, Landed::Near));
            }
        }
    }
}

/// [F3] A jump press is held this many ticks from a crouch: the crouch key let go on the press's tick, the capsule stands a
/// step after (crouch_logic: the target is still 1.1 m at the key's tick), and the jump key is still down then: no crouch
/// state takes a jump (0x2FC230's gate, `docs/notes/crouch_logic.md`).
const CROUCH_JUMP_HOLD_TICKS: u32 = 2;

/// [F3] The client's own refusals of a jump press, counted (exactness S5: of 6,069 lone presses, 1,557 did nothing: in a jump
/// 204, crouched 311, the bar 580, a leg wound 166): presses dropped in the air or the landing of the bot's last jump, and
/// presses from a crouch held on through the crouch's release.
#[cfg(test)]
pub mod press_gate {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

    /// A press let through (0), dropped in the air (1), held through a crouch's release (2).
    pub fn note(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub fn counts() -> [u64; 3] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

pub(in crate::v026g::bots) fn jumping(bot: &mut Bot, keys: u32, by: Option<&'static str>, feet: Vec3, time: u32) -> u32 {
    let firing = keys & key::FIRE != 0;
    // [F3] No press in the air or the landing of the bot's last jump (the client's gate wants the body on the ground,
    // `on_ground` 0x7EF90, and the jump state's landing done, 0x337330): the press would do nothing and the motor would count
    // a try that never was. The window is a short jump's state: its clip's 24 frames at 30 a second, 800 ms
    // (`jump_arc::END_FRAME`, `FPS`; `body::JUMP_AIR_MS`). A sprint jump's state is longer (its prepare and its clip's time
    // scale): a press in that tail is not dropped here, and the client refuses it.
    let airborne = bot.jumping.jump_watch.as_ref().is_some_and(|watch| time < watch.at + super::super::body::JUMP_AIR_MS);
    let by = match by.filter(|_| bot.jumping.jump_hold == 0) {
        Some(_) if airborne => {
            bench!(press_gate::note(1));
            None
        }
        by => by,
    };
    // [F3] A press from a crouch (the key held now or on the tick before) lets the crouch go and holds the jump until the
    // capsule stands.
    let crouched = (keys | bot.keying.sent_keys) & key::CROUCH != 0;
    if let Some(by) = by {
        let lately = firing || bot.keying.fired_at.is_some_and(|at| time < at + JUMP_HOLD_MS);
        bot.jumping.jump_hold = if lately {
            (JUMP_HOLD_MS as f32 / (kin::TICK_S * 1000.0)).round() as u32
        } else {
            1
        };
        if crouched {
            bot.jumping.jump_hold = bot.jumping.jump_hold.max(CROUCH_JUMP_HOLD_TICKS);
            bot.jumping.jump_crouch = true;
            bench!(press_gate::note(2));
        } else {
            bot.jumping.jump_crouch = false;
            bench!(press_gate::note(0));
        }
        bot.jump_followed(time, Some(feet), "jumped again");
        bot.reflex.jumped(by);
        let route = (by == "route").then(|| bot.motor.route_press()).flatten();
        // [owner-5] A sprint gap or rim link pressed without sprint: which gate held the sprint (A386, report R1b).
        if let Some(press) = route
            && let Some(gate) = press.sprint_gate
        {
            let line = super::super::nav_log::sprint_line(press.take_off, press.landing, press.before, &gate.text());
            bot.logs.nav_log.push(super::super::nav_log::Kind::Sprint, time, line);
        }
        if bot.logs.tracing {
            let mut line = serde_json::json!({
                "t": time, "bot": bot.place, "jump": by, "pos": feet.to_array(),
                "firing": lately, "aiming": keys & key::AIM != 0,
            });
            if let Some(route) = route {
                line["try"] = route.tries.into();
                line["from"] = route.take_off.to_array().into();
                line["to"] = route.landing.to_array().into();
                line["before_m"] = route.before.into();
                line["facing"] = route.facing.into();
                line["crouch"] = (keys & key::CROUCH != 0).into();
            }
            bot.logs.traced.push(line);
        }
        bot.jumping.jump_watch = Some(JumpWatch {
            by,
            at: time,
            from: feet,
            route,
            up: None,
            up_reckoned: None,
            landed: None,
            start: None,
        });
    }
    if bot.jumping.jump_hold == 0 {
        if firing {
            bot.keying.fired_at = Some(time);
        }
        return keys;
    }
    bot.jumping.jump_hold -= 1;
    if firing {
        bot.reflex.hold_fire(time);
        bot.reflex.gate_jump(time);
    }
    // [F3] A press from a crouch keeps the crouch key up while the jump is held.
    let crouch = if bot.jumping.jump_crouch { key::CROUCH } else { 0 };
    (keys | key::JUMP) & !key::FIRE & !crouch
}

/// [fix-lip] A take-off this near the feet (across) is the route's own for the guard's take-off note.
const TAKE_OFF_NOTE_M: f32 = 2.0;

/// [fix-lip] The take-off of a jump or drop link of the route's leg the body is on or the next, within [`TAKE_OFF_NOTE_M`] across
/// of `feet`: the link's word and its take-off (the nearest).
pub(super) fn take_off_near(route: &super::super::path::Route, feet: Vec3) -> Option<(&'static str, Vec3)> {
    use super::super::path::Leap;
    let points = route.points();
    let drops = route.drop_landings(route.walked(), route.length());
    (route.segment() + 1..points.len())
        .take(2)
        .filter_map(|k| {
            let word = match points[k].jump {
                Some(Leap::Ledge) => "ledge",
                Some(Leap::SprintLedge) => "sprint-ledge",
                Some(Leap::Gap(_)) => "gap",
                Some(Leap::SprintGap(_)) => "sprint-gap",
                None if drops.contains(&points[k].at) => "drop",
                None => return None,
            };
            let take_off = points[k - 1].at;
            (take_off.distance_xz(feet) <= TAKE_OFF_NOTE_M).then_some((word, take_off))
        })
        .min_by(|a, b| a.1.distance_xz(feet).total_cmp(&b.1.distance_xz(feet)))
}
