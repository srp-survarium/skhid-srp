//! The reflex's part of a smoke: the throw's steps, and the holds it stands at (for a cloud, at a pincer's stage).

use mapdata::Vec3;

use super::super::arc;
use super::super::know::Memory;
use super::super::tuning::CombatTuning;
use super::super::view::{MatchView, Place, PlaceView};
use super::{Override, Reflex};
use super::aim::off_by;
use super::grenade_arc::THROW_SETTLE_MPS;
use super::legs::{Legs, LegsWhy};

/// [smoke] A smoke being thrown with its quick-use key (`smoke::SmokePlan`): from the decision, the view turned to the
/// plan's, the key held, let go, and the look kept until the grenade has left the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SmokeThrowing {
    pub(super) plan: super::super::smoke::SmokePlan,
    /// The quick-use key of the kit's smoke pocket at the decision (`live_grenades::Pockets::smoke_key`).
    pub(super) key: u32,
    pub(super) started: u32,
    pub(super) phase: SmokePhase,
    /// [A208] The hold after the launch, if any.
    pub(super) wait: Option<super::super::smoke::CloudWait>,
}

/// [A208 `smoke.wait_for_cloud`] A hold for a cloud under way: since when (the press for its own smoke), its latest end,
/// and its legs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CloudHolding {
    pub(super) wait: super::super::smoke::CloudWait,
    since: u32,
    until: u32,
    legs: HoldLegs,
}

/// [pincer] A hold at a pincer's stage: where it stands, what it looks at (the objective), since when, and its cap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PincerHolding {
    at: Vec3,
    look: Vec3,
    since: u32,
    until: u32,
}

/// [pincer] Why a hold at a stage ended (`Reflex::take_pincer_end`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PincerEnd {
    /// The drive let it go: the teammate is staged, or gone.
    Released,
    /// Hit since the hold began.
    Hit,
    /// A target taken: a fight.
    Fight,
    /// An enemy its own senses noticed since the hold began.
    Seen,
    /// The hold's cap (`lane_draw::pincer::HOLD_CAP_MS`).
    Cap,
}

/// [A208] Where a hold's legs are: walking the route on to the hold point, or standing at it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum HoldLegs {
    Walking,
    Standing(Vec3),
}

/// [A208] A hold walking to its point stands once this near it, metres.
const HOLD_AT_M: f32 = 1.5;
/// [A208] Two crossings this near are the same one, metres (`crossing_of`'s 2 m steps and a step's slack).
const HOLD_SAME_CROSSING_M: f32 = 3.0;

/// [A208, the bench's] A thrown smoke's crossing, watched until the bot comes to it or this time passes.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CrossingWatch {
    pub(super) for_use: super::super::smoke::SmokeUse,
    line: super::super::smoke::SmokeLine,
    until: u32,
}

/// [A208, the bench's] A thrown smoke's crossing is watched this long from the launch, ms.
#[cfg(test)]
const CROSSING_WATCH_MS: u32 = 15_000;
/// [A208, the bench's] The bot is at its crossing within this, metres (the throw classes' 2.5 m).
#[cfg(test)]
const CROSSING_AT_M: f32 = 2.5;

/// Where a smoke throw is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SmokePhase {
    /// The view turning to the plan's.
    Turning,
    /// The key down since this time.
    Held(u32),
    /// Let go at this time: the look kept until the launch.
    Released(u32),
}

impl Reflex {
    /// The smoke notes of the last ticks (a target lost to smoke, a spray begun and ended), for the bot's log.
    pub(crate) fn take_smoke_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.smoke.smoke_notes)
    }

    /// A smoke note of the senses, kept with the reflex's until its think takes them.
    pub(crate) fn note_smoke(&mut self, text: String) {
        self.smoke.smoke_notes.push(text);
    }

    /// The senses lost `who` behind leaves (`know::noticing`): a note, and if he is the target the aim fires no longer at the place
    /// where he was, as at one lost to smoke.
    pub(crate) fn lost_to_leaves(&mut self, who: Place) {
        self.smoke.smoke_lost |= self.engage.target == Some(who);
        self.note_smoke(format!("lost player {who} to leaves"));
    }

    /// [smoke] The quick-use key that throws a smoke from the kit now ([`super::super::view::Tracker::smoke_key`]).
    pub(crate) fn set_smoke_key(&mut self, key: Option<u32>) {
        self.smoke.smoke_key = key;
    }

    /// [smoke] Whether the kit has a smoke to throw now, and no throw is under way.
    pub(crate) fn can_smoke(&self) -> bool {
        // [Gap 7] No throw with both hands broken (0x2E40EC), as of its last tick.
        let hands = self.moment.last_tick.is_none_or(|now| !self.hands_broken(now));
        let cooled = self.moment.last_tick.is_none_or(|now| now >= self.smoke.smoke_abort_until);
        hands
            && cooled
            && !self.grenades.on_hold
            && self.smoke.smoke_key.is_some()
            && self.smoke.smoke_throw.is_none()
            && self.grenades.throw.is_none()
            && self.waits.cloud_hold.is_none()
    }

    /// [A208 `smoke.wait_for_cloud`] Whether it holds for a cloud now.
    pub(crate) fn holds_for_cloud(&self) -> bool {
        self.waits.cloud_hold.is_some()
    }

    /// [patch 180] How many cloud holds a toxic cloud ended.
    pub(crate) fn toxic_hold_ends(&self) -> u32 {
        self.waits.toxic_hold_ends
    }

    /// [A208 `smoke.wait_for_cloud`] A hold for a mate's cloud from now (`smoke::WaitsFor::Mates`), if nothing has the
    /// legs: no throw, no hold, no target. Whether it was begun.
    pub(crate) fn hold_for_cloud(&mut self, wait: super::super::smoke::CloudWait, me: &PlaceView, now: u32) -> bool {
        if self.waits.cloud_hold.is_some() || self.smoke.smoke_throw.is_some() || self.grenades.throw.is_some() || self.engage.target.is_some() {
            return false;
        }
        // One hold a crossing: one ended there (a hit, an enemy close, the cap) is not begun again for the same cloud.
        if self
            .waits.hold_ended
            .is_some_and(|(crossing, ended)| crossing.distance_xz(wait.line.crossing) <= HOLD_SAME_CROSSING_M && now < ended + wait.cap_ms)
        {
            return false;
        }
        self.begin_hold(wait, me, now);
        true
    }

    /// [A208] A hold begun, counted from `since`.
    fn begin_hold(&mut self, wait: super::super::smoke::CloudWait, me: &PlaceView, since: u32) {
        let legs = if me.feet.distance_xz(wait.hold) <= HOLD_AT_M { HoldLegs::Standing(me.feet) } else { HoldLegs::Walking };
        self.waits.cloud_hold = Some(CloudHolding { wait, since, until: since.saturating_add(wait.cap_ms), legs });
        #[cfg(test)]
        super::super::smoke::tally::wait(me.side, wait.waits_for, super::super::smoke::tally::Wait::Begun, 1);
    }

    /// [pincer] A hold at a pincer's stage `at` from `now`, looking at `look`, for at most `cap_ms` (a hold under way is replaced).
    pub(crate) fn hold_for_pincer(&mut self, at: Vec3, look: Vec3, now: u32, cap_ms: u32) {
        self.waits.pincer_hold = Some(PincerHolding { at, look, since: now, until: now.saturating_add(cap_ms) });
        self.waits.pincer_ended = None;
    }

    /// [pincer] The drive lets the hold go (the teammate staged, or gone): it ends as [`PincerEnd::Released`].
    pub(crate) fn release_pincer(&mut self, now: u32) {
        if let Some(h) = self.waits.pincer_hold.take() {
            self.waits.pincer_ended = Some((PincerEnd::Released, now.saturating_sub(h.since)));
        }
    }

    /// [pincer] Whether it holds at a stage now.
    #[cfg(test)]
    pub(super) fn holds_for_pincer(&self) -> bool {
        self.waits.pincer_hold.is_some()
    }

    /// [pincer] How the last hold at a stage ended and how long it held, ms, once.
    pub(crate) fn take_pincer_end(&mut self) -> Option<(PincerEnd, u32)> {
        self.waits.pincer_ended.take()
    }

    /// [smoke] A smoke thrown at `plan` from now, if the kit has one and the hands are free: no throw under way, no
    /// target, no reload or weapon switch. Whether it was begun.
    /// With `wait` (`smoke::CloudWait::of`, `smoke.wait_for_cloud`), after the launch it holds short of the plan's
    /// crossing until the cloud hides the line.
    pub(crate) fn start_smoke(&mut self, plan: super::super::smoke::SmokePlan, now: u32, wait: Option<super::super::smoke::CloudWait>) -> bool {
        if now < self.smoke.smoke_abort_until {
            return false;
        }
        let Some(key) = self.smoke.smoke_key.filter(|_| self.can_smoke()) else {
            return false;
        };
        // A smoke waits for no target, except an AntiSniper smoke against the exact sniper that outranges
        // this bot (`outranged_by`): never drop a gun mid-close-range duel.
        let outranged_target = self.outrange.outranged_by.is_some_and(|o| Some(o.who) == self.engage.target);
        let fighting = self.engage.target.is_some()
            && !(plan.for_use == super::super::smoke::SmokeUse::AntiSniper && outranged_target);
        if fighting || now < self.gun.busy_until {
            if fighting {
                log::debug!(
                    "reflex: start_smoke refused ({:?}) while fighting target {:?} (outranged_by={:?})",
                    plan.for_use,
                    self.engage.target,
                    self.outrange.outranged_by.map(|o| o.who)
                );
            }
            return false;
        }
        self.smoke.smoke_throw = Some(SmokeThrowing {
            plan,
            key,
            started: now,
            phase: SmokePhase::Turning,
            wait,
        });
        match plan.for_use {
            super::super::smoke::SmokeUse::CrossLane => self.smoke.lane_smokes += 1,
            super::super::smoke::SmokeUse::AntiSniper => self.smoke.sniper_smokes += 1,
            _ => {}
        }
        true
    }

    /// [smoke] The lane smokes begun this life.
    pub(crate) fn lane_smokes(&self) -> u32 {
        self.smoke.lane_smokes
    }

    /// [smoke] The sniper smokes begun this life.
    pub(crate) fn sniper_smokes(&self) -> u32 {
        self.smoke.sniper_smokes
    }

    /// Re-verifies a planned smoke throw from `me`'s settled feet and actual crouch height just
    /// before pulling the pin: first re-flies the planned `(yaw, pitch)` directly (avoiding
    /// roll-compounding from re-aiming at `plan.at` which is the rolled `rest`), then falls back to
    /// up to 3 bounded `Reach::aim` probes (`plan.at`, then ±1.5 m along `plan.line`) only if the
    /// planned arc now clips or bounces short after coasting. Rejects blocked arcs and near-thrower
    /// wall bounces (`smoke_landing_ok`).
    pub(super) fn reverify_smoke_aim(
        mesh: &mapdata::RayTree,
        me: &PlaceView,
        plan: &super::super::smoke::SmokePlan,
        hold_ms: u32,
        throw_power: f32,
    ) -> Option<super::super::smoke::SmokeAim> {
        let reach = super::super::smoke::Reach {
            mesh,
            grenade: super::super::smoke::SmokeGrenade::of_game_data().thrown_with(throw_power),
            thrower: arc::Thrower {
                feet: me.feet,
                crouched: me.throw_crouched(),
                launch_ms: arc::launch_after_ms(hold_ms),
            },
            side: me.side,
        };
        if let Some(aim) = reach.check_aim(plan.aim.yaw, plan.aim.pitch)
            && super::super::smoke::smoke_landing_ok(me.feet, plan.at, aim.rest)
        {
            return Some(aim);
        }
        if let Some(aim) = reach.aim(plan.at)
            && super::super::smoke::smoke_landing_ok(me.feet, plan.at, aim.rest)
        {
            return Some(aim);
        }
        // Up to 2 bounded fallback probes shifted ±1.5 m along the planned smoke line.
        let along = Vec3::new(plan.line.eye.x - plan.line.target.x, 0.0, plan.line.eye.z - plan.line.target.z);
        let len = along.x.hypot(along.z);
        if len <= 1e-3 {
            return None;
        }
        let unit = along * (1.0 / len);
        for shift in [1.5_f32, -1.5_f32] {
            let probe = plan.at + unit * shift;
            let Some(floor) = reach.floor(probe) else {
                continue;
            };
            let Some(aim) = reach.aim(floor) else {
                continue;
            };
            if super::super::smoke::smoke_landing_ok(me.feet, floor, aim.rest)
                && aim.rest.distance_xz(plan.at) <= 4.0
            {
                return Some(aim);
            }
        }
        None
    }

    /// [smoke] A smoke throw's tick ([`SmokeThrowing`]): the bot stands, waits for coasting
    /// horizontal speed to settle, turns to the plan's view, re-verifies the arc from its settled
    /// stance, holds the key `smoke_hold_ms` (the humans' median: no draw) once within
    /// `grenade_within_deg`, lets go, and keeps the look to the launch (`arc::launch_after_ms` of
    /// that hold) and `grenade_look_after_ms` more. Given up after `grenade_give_up_ms` without a
    /// press. `None`: no smoke throw this tick.
    pub(super) fn smoke_throwing(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        memory: &Memory,
        now: u32,
        c: &CombatTuning,
        settle_s: f32,
    ) -> Option<Override> {
        let mut t = self.smoke.smoke_throw?;
        let mut look = me.eye() + arc::view_forward(t.plan.aim.yaw, t.plan.aim.pitch) * 10.0;
        let hold_ms = c.smoke_hold_ms;
        let mut keys = 0;
        match t.phase {
            // Abort cleanly before pin pull if carrying, hands broken, freshly hit, or a close/non-outranging enemy is spotted.
            SmokePhase::Turning if me.carried.hands_full() => {
                self.smoke.smoke_throw = None;
                self.smoke.smoke_notes.push(format!("gave up a smoke for {:?}: carrying", t.plan.for_use));
                #[cfg(test)]
                super::super::smoke::tally::thrown(me.side, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning if self.hands_broken(now) => {
                log::debug!("reflex: cancelling smoke throw ({:?}) before press: hands broken", t.plan.for_use);
                self.smoke.smoke_throw = None;
                self.smoke.smoke_notes.push(format!("gave up a smoke for {:?}: hands broken", t.plan.for_use));
                #[cfg(test)]
                super::super::smoke::tally::thrown(me.side, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning if self.hit_since(t.started) => {
                log::debug!("reflex: cancelling smoke throw ({:?}) before press: hit during turn", t.plan.for_use);
                self.smoke.smoke_throw = None;
                self.smoke.smoke_notes.push(format!("gave up a smoke for {:?}: hit", t.plan.for_use));
                #[cfg(test)]
                super::super::smoke::tally::thrown(me.side, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning
                if {
                    let outranged_ok = |who: Place| {
                        t.plan.for_use == super::super::smoke::SmokeUse::AntiSniper
                            && self.outrange.outranged_by.is_some_and(|o| o.who == who)
                    };
                    self.engage.target.is_some_and(|who| !outranged_ok(who))
                        || memory
                            .all_seen(now, view.clock)
                            .iter()
                            .any(|seen| !outranged_ok(seen.who()))
                } =>
            {
                log::debug!("reflex: cancelling smoke throw ({:?}) before press: enemy spotted", t.plan.for_use);
                self.smoke.smoke_throw = None;
                self.smoke.smoke_notes.push(format!("gave up a smoke for {:?}: enemy spotted", t.plan.for_use));
                #[cfg(test)]
                super::super::smoke::tally::thrown(me.side, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning
                if me.speed() <= THROW_SETTLE_MPS
                    && off_by(me, look, (0.0, 0.0)) <= c.grenade_within_deg.to_radians() =>
            {
                if let Some(mesh) = self.aim.sight.ground() {
                    let Some(aim) = Self::reverify_smoke_aim(&mesh, me, &t.plan, hold_ms, self.grenades.throw_power) else {
                        log::debug!(
                            "reflex: cancelling smoke throw ({:?}) before press: re-verified arc blocked or too close",
                            t.plan.for_use
                        );
                        self.smoke.smoke_throw = None;
                        self.smoke.smoke_abort_until = now.saturating_add(4_000);
                        self.smoke.smoke_notes.push(format!(
                            "gave up a smoke for {:?}: re-verified arc blocked or too close",
                            t.plan.for_use
                        ));
                        #[cfg(test)]
                        super::super::smoke::tally::thrown(me.side, t.plan.for_use, false);
                        return None;
                    };
                    t.plan.aim = aim;
                    look = me.eye() + arc::view_forward(aim.yaw, aim.pitch) * 10.0;
                    if off_by(me, look, (0.0, 0.0)) <= c.grenade_within_deg.to_radians() {
                        t.phase = SmokePhase::Held(now);
                        keys = t.key;
                    } else if now >= t.started + c.grenade_give_up_ms {
                        self.smoke.smoke_throw = None;
                        self.smoke.smoke_notes.push(format!("gave up a smoke for {:?}: the view did not come round", t.plan.for_use));
                        #[cfg(test)]
                        super::super::smoke::tally::thrown(me.side, t.plan.for_use, false);
                        return None;
                    }
                } else {
                    t.phase = SmokePhase::Held(now);
                    keys = t.key;
                }
            }
            SmokePhase::Turning if now >= t.started + c.grenade_give_up_ms => {
                self.smoke.smoke_throw = None;
                self.smoke.smoke_notes.push(format!("gave up a smoke for {:?}: the view did not come round", t.plan.for_use));
                #[cfg(test)]
                super::super::smoke::tally::thrown(me.side, t.plan.for_use, false);
                return None;
            }
            SmokePhase::Turning => {}
            SmokePhase::Held(pressed) if now < pressed + hold_ms => keys = t.key,
            SmokePhase::Held(pressed) => {
                t.phase = SmokePhase::Released(pressed);
                let at = t.plan.at;
                self.smoke.smoke_notes.push(format!(
                    "throws a smoke for {:?} at ({:.1}, {:.1}, {:.1}), covering {:.1} m of its line",
                    t.plan.for_use, at.x, at.y, at.z, t.plan.covers_m
                ));
                #[cfg(test)]
                {
                    super::super::smoke::tally::thrown(me.side, t.plan.for_use, true);
                    super::super::smoke::tally::threw(me.place, now);
                    if let Some(w) = self.smoke.crossing_watch.take() {
                        super::super::smoke::tally::wait(me.side, super::super::smoke::WaitsFor::Own(w.for_use), super::super::smoke::tally::Wait::CrossedNever, 1);
                    }
                    self.smoke.crossing_watch =
                        Some(CrossingWatch { for_use: t.plan.for_use, line: t.plan.line, until: now + CROSSING_WATCH_MS });
                }
            }
            SmokePhase::Released(pressed) if now >= pressed + arc::launch_after_ms(hold_ms) + c.grenade_look_after_ms => {
                self.smoke.smoke_throw = None;
                // [A208] Its cloud first: the hold, counted from the press.
                if let Some(wait) = t.wait {
                    self.begin_hold(wait, me, pressed);
                }
                return None;
            }
            SmokePhase::Released(_) => {}
        }
        self.smoke.smoke_throw = Some(t);
        Some(Override {
            look_at: Some(look),
            turn_time_s: Some(settle_s * 0.5),
            keys,
            legs: Some(Legs {
                at: me.feet,
                within_m: 1.0,
                run: false,
                crouch: me.crouched(),
                why: LegsWhy::ThrowingSmoke,
            }),
            band_m: self.outrange.band,
            ..Override::default()
        })
    }

    /// [A208 `smoke.wait_for_cloud`] A hold for a cloud: walking its route on (no override: the drive walks it) to the
    /// hold point, then standing there looking at the threat's eye, until the clouds hide the line, a target that is
    /// not the threat, a hit since the hold began, an enemy its own senses put within `close_m` lately, or the cap.
    /// `None`: no hold, or walking to it.
    pub(super) fn cloud_holding(&mut self, me: &PlaceView, view: &MatchView, memory: &Memory, now: u32, settle_s: f32) -> Option<Override> {
        use super::super::smoke::HoldEnd;
        let mut h = self.waits.cloud_hold?;
        let w = h.wait;
        let hit = |at: Option<u32>| at.is_some_and(|at| at >= h.since);
        let close = || {
            memory.tracks().iter().any(|track| {
                track.own.is_some_and(|(at, time)| now.saturating_sub(time) <= w.close_sensed_ms && at.distance_xz(me.feet) <= w.close_m)
            })
        };
        let end = if view.smoke.toxic_at(me.feet, super::super::smoke::MatchMs(now)).is_some() {
            Some(HoldEnd::Toxic)
        } else if w.hidden(&view.smoke, now) {
            Some(HoldEnd::Hidden)
        } else if self.engage.target.is_some_and(|target| Some(target) != w.threat) {
            Some(HoldEnd::Fight)
        } else if hit(self.hits.hit_at) || hit(self.hits.bullet_hit_at) {
            Some(HoldEnd::Hit)
        } else if close() {
            Some(HoldEnd::Close)
        } else if now >= h.until {
            Some(HoldEnd::Cap)
        } else {
            None
        };
        if let Some(why) = end {
            self.waits.cloud_hold = None;
            self.waits.hold_ended = Some((w.line.crossing, now));
            self.waits.toxic_hold_ends += u32::from(why == HoldEnd::Toxic);
            self.smoke.smoke_notes.push(format!("walks on after holding for the cloud ({:?}): {why:?}", w.waits_for));
            #[cfg(test)]
            {
                use super::super::smoke::tally::{self, Wait};
                tally::wait(me.side, w.waits_for, Wait::ended(why), 1);
                tally::wait(me.side, w.waits_for, Wait::HeldMs, u64::from(now.saturating_sub(h.since)));
            }
            return None;
        }
        // At the hold point, or nearer the crossing than it is (the route bent round it): it stands there.
        if h.legs == HoldLegs::Walking
            && (me.feet.distance_xz(w.hold) <= HOLD_AT_M || me.feet.distance_xz(w.line.crossing) <= w.hold.distance_xz(w.line.crossing))
        {
            h.legs = HoldLegs::Standing(me.feet);
        }
        self.waits.cloud_hold = Some(h);
        let HoldLegs::Standing(at) = h.legs else {
            return None;
        };
        Some(Override {
            look_at: Some(w.line.eye),
            turn_time_s: Some(settle_s),
            legs: Some(Legs { at, within_m: 1.0, run: false, crouch: me.crouched(), why: LegsWhy::WaitingForCloud }),
            band_m: self.outrange.band,
            ..Override::default()
        })
    }

    /// [pincer] A hold at a stage: standing there looking at the objective until the drive lets it go, or at once on a hit since the
    /// hold began, a target (a fight), an enemy its own senses noticed since it began, or the cap. `None`: no hold.
    pub(super) fn pincer_holding(&mut self, me: &PlaceView, memory: &Memory, now: u32, settle_s: f32) -> Option<Override> {
        let h = self.waits.pincer_hold?;
        let hit = |at: Option<u32>| at.is_some_and(|at| at >= h.since);
        let end = if hit(self.hits.hit_at) || hit(self.hits.bullet_hit_at) {
            Some(PincerEnd::Hit)
        } else if self.engage.target.is_some() {
            Some(PincerEnd::Fight)
        } else if memory.tracks().iter().any(|track| track.own.is_some_and(|(_, time)| time >= h.since)) {
            Some(PincerEnd::Seen)
        } else if now >= h.until {
            Some(PincerEnd::Cap)
        } else {
            None
        };
        if let Some(why) = end {
            self.waits.pincer_hold = None;
            self.waits.pincer_ended = Some((why, now.saturating_sub(h.since)));
            return None;
        }
        Some(Override {
            look_at: Some(h.look),
            turn_time_s: Some(settle_s),
            legs: Some(Legs { at: h.at, within_m: 1.0, run: false, crouch: me.crouched(), why: LegsWhy::PincerHold }),
            band_m: self.outrange.band,
            ..Override::default()
        })
    }

    /// [A208, the bench's] The last thrown smoke's crossing: reached (within [`CROSSING_AT_M`]) with its line hidden from
    /// the client's eyes (`smoke::Forming::Client`, the default thinness) or open, or not reached in time.
    #[cfg(test)]
    pub(super) fn watch_crossing(&mut self, me: &PlaceView, view: &MatchView, now: u32) {
        use super::super::smoke::tally::Wait;
        let Some(w) = self.smoke.crossing_watch else {
            return;
        };
        let what = if me.feet.distance_xz(w.line.crossing) <= CROSSING_AT_M {
            let veil = super::super::smoke::Veil::Smoke {
                clouds: view.smoke.all(),
                at: super::super::smoke::MatchMs(now),
                thin_m: super::super::tuning::SmokeTuning::default().thin_m.get(),
                forming: super::super::smoke::Forming::Client,
            };
            if veil.hides(w.line.eye, w.line.target) { Wait::CrossedHidden } else { Wait::CrossedOpen }
        } else if now >= w.until {
            Wait::CrossedNever
        } else {
            return;
        };
        self.smoke.crossing_watch = None;
        super::super::smoke::tally::wait(me.side, super::super::smoke::WaitsFor::Own(w.for_use), what, 1);
    }
}
