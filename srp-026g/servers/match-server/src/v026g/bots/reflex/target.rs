//! Whom the reflex fights and where it looks: the pick of a target, the threats and sounds it turns to, the enemies it keeps watch
//! on.

use mapdata::Vec3;

use crate::v026g::drive::key;
use super::super::geom::{step_along, yaw_to};
use super::super::guns::Handling;
use super::super::kin::wrap;
use super::super::know::{Memory, SeenTrack, Source, TeamKnowledge};
use super::super::rng::Rng;
use super::super::signals::mix;
use super::super::tactics::Tactics;
use super::super::tuning::{AimTuning, CombatTuning};
use super::super::view::{CHEST, MatchView, Place, PlaceView, SoundKind, still_eye};
#[cfg(test)]
use super::super::worth::WorthStats;
use super::super::worth::Worth;
use super::{Reflex, Situation, ThinkView};
use super::cover::anti_preaim_duration_ms;
use super::fire::presses_more;
use super::gates::LOST_MS;
use super::matchup::{HeldOff, HitBy, Sights, looks_off};
use super::stats::hit_marks;

/// An enemy sensed firing lately ([`Reflex::threats`]): who, where, the place's error, seen now.
type Sensed = (Place, Vec3, f32, bool);

/// The nearest Heard or Told track sensed within `fresh_ms` and within `max_m` of `feet`, with the time it was sensed.
pub(super) fn nearest_heard_or_told(memory: &Memory, feet: Vec3, now: u32, fresh_ms: u32, max_m: f32) -> Option<(Vec3, u32)> {
    memory
        .tracks()
        .iter()
        .filter(|t| matches!(t.source, Source::Heard | Source::Told { .. }))
        .filter(|t| now.saturating_sub(t.time) <= fresh_ms && t.at.distance_xz(feet) <= max_m)
        .min_by(|a, b| a.at.distance_xz(feet).total_cmp(&b.at.distance_xz(feet)))
        .map(|t| (t.at, t.time))
}

/// An enemy sensed staying at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Camp {
    pub(super) who: Place,
    pub(super) at: Vec3,
    pub(super) since: u32,
    pub(super) last: u32,
}

/// A threat to turn to: a hit's likely shooter, or a near shot heard from
/// outside the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Threat {
    /// Where it was sensed, and that place's error, metres.
    pub(super) at: Vec3,
    pub(super) error_m: f32,
    pub(super) until: u32,
    /// Made by a hit (play 7 hides from it).
    pub(super) hit: bool,
    /// Only a direction (the HUD's hit marker): `at` is a point along it
    /// at `hit_look_m`, not where the shooter is.
    pub(super) bearing: Option<f32>,
}

impl Reflex {
    pub(crate) fn target(&self) -> Option<Place> {
        self.engage.target
    }

    /// The hit that it turns to: where the shooter is, and with a bearing only the way that it came from, along which the place lies.
    pub(crate) fn hit_from(&self) -> Option<(Vec3, Option<f32>)> {
        self.looks.threat.filter(|threat| threat.hit).map(|threat| (threat.at, threat.bearing))
    }

    /// Match time (ms) when this bot last had a visible enemy in its reflex, or `0` if none yet.
    pub(crate) fn last_seen(&self) -> u32 {
        self.engage.last_seen
    }

    /// The target as seen: noticed ([`Memory::seen`]).
    pub(super) fn seen_target(
        &self,
        memory: &Memory,
        target: Place,
        now: u32,
        sight_now: u32,
    ) -> Option<SeenTrack> {
        memory.seen(target, now, sight_now)
    }

    /// The target is no more (none seen): [measure] noted as lost at `now`.
    pub(super) fn lose_target(&mut self, now: u32) {
        self.footwork.anti_preaim_until = None;
        if let Some(who) = self.engage.target.take() {
            self.engage.lost = Some((who, now));
        }
    }

    #[cfg(test)]
    pub(crate) fn worth_stats(&self) -> WorthStats {
        self.worth.worth_stats
    }

    /// The notes of the decisions the worth made since the last call (a target taken for what he is
    /// worth, a flank glance): one per decision.
    pub(crate) fn take_worth_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.worth.worth_notes)
    }

    /// The world's word on the last bullet that hit this bot (none: no hit in its life so far).
    pub(crate) fn bullet_hit(&mut self, last_hit_ms: Option<u32>) {
        self.hits.bullet_hit_at = last_hit_ms;
    }

    /// Hit with no shooter sensed at the last think: where it stood and
    /// the direction its HUD's hit marker showed, once (its team's
    /// "shot from there" callout).
    pub(crate) fn take_hit_note(&mut self) -> Option<(Vec3, f32)> {
        self.hits.hit_note.take()
    }

    /// [A227] The hit marker's direction its look is on at `now` (a threat the marker made, under way).
    #[cfg(test)]
    pub(crate) fn marker(&self, now: u32) -> Option<f32> {
        self.looks.threat.filter(|t| now < t.until).and_then(|t| t.bearing)
    }

    /// Maximum acquisition / firing ceiling for the currently held weapon:
    /// `bolt_range_m` for bolt-action rifles, `aim.range_m` otherwise, capped by `gun.max_engage_m`.
    pub(super) fn target_ceiling_m(&self, aim: &AimTuning) -> f32 {
        let gun = self.held_gun();
        let ceiling = if gun.handling == Handling::Bolt {
            aim.combat.fire.bolt_range_m.max(aim.range_m)
        } else {
            aim.range_m
        };
        gun.max_engage_m.map_or(ceiling, |cap| ceiling.min(cap))
    }

    /// How far this man fires the gun in his hands, metres.
    pub(in super::super) fn fires_to_m(&self, aim: &AimTuning) -> f32 {
        aim.combat.fire_range_m(self.held_gun(), self.target_ceiling_m(aim))
    }

    /// Effective shootable range for the currently held weapon at `now`
    /// (widened to the ceiling for `hit_shot_ms` after a combat hit).
    pub(super) fn shoot_range_m(&self, now: u32, aim: &AimTuning) -> f32 {
        let ceiling_m = self.target_ceiling_m(aim);
        let c = &aim.combat;
        if self.hits.hit_at.is_some_and(|at| now < at + c.hit_shot_ms) {
            ceiling_m
        } else {
            c.fire_range_m(self.held_gun(), ceiling_m)
        }
    }

    /// [pincer] Whether it was hit at or after `since` (ms).
    pub(crate) fn hit_since(&self, since: u32) -> bool {
        self.hits.hit_at.is_some_and(|at| at >= since) || self.hits.bullet_hit_at.is_some_and(|at| at >= since)
    }

    /// The target among the seen enemies: the present one if still seen,
    /// else the nearest in range, a wounded one counting nearer (with the
    /// view), but not over a nearer one who has the bot in his sights
    /// ([`Self::in_his_sights`]); or a sound to turn to.
    #[allow(clippy::too_many_arguments, reason = "a think's and a tick's calls, each with what it has of the situation")]
    pub(super) fn choose(
        &mut self,
        me: &PlaceView,
        view: Option<&MatchView>,
        tactics: Option<&Tactics>,
        team: Option<&TeamKnowledge>,
        memory: &Memory,
        now: u32,
        aim: &AimTuning,
        skill: f32,
        rng: &mut Rng,
    ) {
        let c = &aim.combat;
        let worth = view.map(|view| Worth {
            view,
            known: &self.worth.known,
            hurt_m: c.wounded_bonus_m,
            quarry_m: c.worth.quarry_m,
        });
        let sight_now = view.map_or(now, |v| v.clock);
        let mut seen = memory.all_seen(now, sight_now);
        // A target taken back before he is noticed again stays one.
        if let Some(track) = self
            .engage.target
            .and_then(|target| self.seen_target(memory, target, now, sight_now))
            .filter(|t| !seen.iter().any(|s| s.who() == t.who()))
        {
            seen.push(track);
        }
        seen.retain(|t| !self.protection.unaware.contains(&t.who()));
        let ceiling_m = self.target_ceiling_m(aim);
        let shoot_range_m = self.shoot_range_m(now, aim);
        let in_range = |t: &&SeenTrack| t.at().distance_xz(me.feet) <= ceiling_m;
        // [Gap 8] While a seen enemy in range can be hurt, those who cannot are no targets.
        if seen.iter().filter(in_range).any(|t| !self.unhurtable(t.who(), now)) {
            seen.retain(|t| !self.unhurtable(t.who(), now));
        }
        let is_chosen_last = |t: &SeenTrack| view.is_some_and(|view| view.relations.treated(t.who()).chosen_last);
        if seen.iter().filter(in_range).any(|t| !is_chosen_last(t)) {
            seen.retain(|t| !is_chosen_last(t));
        }
        let d = |t: &SeenTrack| t.at().distance_xz(me.feet);
        // The present target, unless another seen enemy presses more
        // ([`Self::presses_more`]).
        let keep = self
            .engage.target
            .and_then(|target| seen.iter().filter(in_range).find(|t| t.who() == target))
            .filter(|kept| {
                !seen.iter().filter(in_range).any(|t| {
                    t.who() != kept.who() && presses_more(me, kept, t, shoot_range_m, c)
                })
            });
        // A threat's shooter seen: him before any other.
        // A marker's direction: a seen enemy near that direction, the
        // nearest first.
        let shooter = self.looks.threat.filter(|t| now < t.until).and_then(|threat| {
            if let Some(toward) = threat.bearing {
                let off = |t: &SeenTrack| wrap(yaw_to(me.feet, t.at()) - toward).abs();
                return seen
                    .iter()
                    .filter(in_range)
                    .filter(|t| off(t) <= c.hit_match_deg.to_radians())
                    .min_by(|a, b| d(a).total_cmp(&d(b)));
            }
            let off = |t: &SeenTrack| t.at().distance_xz(threat.at);
            seen.iter()
                .filter(in_range)
                .filter(|t| off(t) <= c.threat_match_m + threat.error_m)
                .min_by(|a, b| off(a).total_cmp(&off(b)))
        });
        if shooter.is_some() {
            self.looks.threat = None;
        }
        // Nearer counts, and so does what he is worth (a hurt enemy: [`Worth::of`]), except over a nearer enemy who
        // has the bot in his sights ([FT2], [`Self::in_his_sights`]): no worth counts for an enemy farther than him who
        // does not have the bot in his own sights.
        let worth_of = |t: &SeenTrack| worth.as_ref().map_or(0.0, |w| w.of(t.who()));
        // [FT2] The worth's pick that a nearer enemy with the bot in his sights took instead, that enemy and why, and
        // whether the one taken has the bot in his sights.
        let mut held_off: Option<HeldOff> = None;
        let choice = shooter.or(keep).or_else(|| {
            let pick = |withheld: &dyn Fn(&SeenTrack) -> bool| {
                let score = |t: &SeenTrack| d(t) - if withheld(t) { 0.0 } else { worth_of(t) };
                seen.iter().filter(in_range).min_by(|a, b| {
                    let a_out = d(a) > shoot_range_m;
                    let b_out = d(b) > shoot_range_m;
                    a_out.cmp(&b_out).then_with(|| score(a).total_cmp(&score(b)))
                })
            };
            let sights: Vec<(&SeenTrack, Sights)> = seen
                .iter()
                .filter(in_range)
                .filter_map(|t| self.in_his_sights(me, view, t, now, c).map(|why| (t, why)))
                .collect();
            if sights.is_empty() {
                return pick(&|_| false);
            }
            let sights_of = |t: &SeenTrack| sights.iter().find(|(s, _)| s.who() == t.who()).map(|&(_, why)| why);
            // A nearer enemy with the bot in his sights, for `t` who does not have it in his own.
            let nearer_sights = |t: &SeenTrack| {
                sights_of(t).is_none().then_some(())?;
                sights
                    .iter()
                    .filter(|(s, _)| d(s) < d(t))
                    .min_by(|a, b| d(a.0).total_cmp(&d(b.0)))
            };
            let taken = pick(&|t| nearer_sights(t).is_some());
            if let (Some(taken), Some(by_worth)) = (taken, pick(&|_| false))
                && taken.who() != by_worth.who()
                && let Some(&(nearer, why)) = nearer_sights(by_worth)
            {
                held_off = Some(HeldOff {
                    by_worth: by_worth.who(),
                    nearer: (nearer.who(), why),
                    taken_sights: sights_of(taken),
                });
            }
            taken
        });
        match choice {
            Some(track) if Some(track.who()) != self.engage.target => {
                // Taken for what he is worth, not for being the nearest: counted and noted once.
                let nearest = seen
                    .iter()
                    .filter(in_range)
                    .min_by(|a, b| d(a).total_cmp(&d(b)));
                if let (Some(w), Some(near), None) = (worth.as_ref(), nearest, shooter)
                    && near.who() != track.who()
                    && let Some(why) = w.why(track.who())
                {
                    self.worth.worth_stats.count(why, self.engage.target.is_some());
                    // [FT2] Which way the nearer one looks: he does not have the bot in his sights (then no worth would
                    // count over him).
                    let looks = view
                        .and_then(|v| v.place(near.who()))
                        .map(|him| looks_off(him.yaw, near.at(), me.feet).to_degrees())
                        .map(|off| format!("; he looks {off:.0} deg off me"))
                        .unwrap_or_default();
                    self.worth.worth_notes.push(format!(
                        "targets {} ({}) over the nearer {}: worth {:.0} m, {:.0} m away against {:.0} m{looks}",
                        track.who(),
                        why.name(),
                        near.who(),
                        w.of(track.who()),
                        d(track),
                        d(near),
                    ));
                }
                // [FT2] The worth's pick passed over for a nearer enemy who has the bot in his sights: noted; counted
                // when the one taken has the bot in his sights (it answered the man aiming at it or shooting it).
                if let (Some(w), Some(HeldOff { by_worth, nearer: (nearer, sights), taken_sights })) =
                    (worth.as_ref(), held_off)
                    && let Some(why) = w.why(by_worth)
                {
                    if taken_sights.is_some() {
                        self.worth.worth_stats.held_off += 1;
                    }
                    let at = |who: Place| seen.iter().find(|t| t.who() == who).map_or(0.0, &d);
                    let taken_is = taken_sights.map_or_else(|| "not in my sights".to_owned(), |s| s.to_string());
                    self.worth.worth_notes.push(format!(
                        "targets {} over {} ({}): the nearer {} {sights}, {:.0} m away; {} {taken_is}, {:.0} m away \
                         against {:.0} m",
                        track.who(),
                        by_worth,
                        why.name(),
                        nearer,
                        at(nearer),
                        track.who(),
                        at(track.who()),
                        at(by_worth),
                    ));
                }
                self.smoke.smoke_lost = false;
                self.engage.reacquired = self
                    .engage.lost
                    .is_some_and(|(who, at)| who == track.who() && now <= at + LOST_MS);
                self.engage.target = Some(track.who());
                self.engage.since = now;
                // A fresh target: the aim starts well off and settles.
                let class = aim.combat.fire.class_of(self.hands().held().gun);
                let error = (aim.angle(aim.error_deg, skill, class) * self.aim_spread_at(now)).to_radians() * 3.0;
                self.aim.error = (rng.range(-error, error), rng.range(-error, error) * 0.5);
                // The first shot a reaction after noticing.
                let t = track.track();
                let noticed = t.sight_since.unwrap_or(now) + t.notice_ms;
                let reaction = mix(aim.reaction_ms, skill).max(0.0) * rng.range(0.85, 1.15);
                self.engage.first_shot_at = noticed.max(self.engage.since.min(noticed)) + reaction as u32;
                self.looks.sound = None;
                let c = &aim.combat;
                self.aim.ads_near = rng.unit() < c.ads_near_chance;
                let gun = self.hands().held().gun;
                let is_bolt = gun.handling == Handling::Bolt;
                let wants_crouch = rng.unit() < c.fire.crouch_chance(gun, c.sniper_crouch_chance);
                let dist = me.feet.distance_xz(track.at());
                let is_held_shooter = team.is_some_and(|t| {
                    t.orders.threat
                        .held
                        .iter()
                        .any(|l| l.shooter == track.who() && l.kills >= 1)
                });
                let on_tight_ledge = tactics.is_some_and(|t| {
                    t.world.grid.locate(me.feet, 1.5).is_some_and(|n| {
                        t.world.grid.is_lip(n)
                            || t.world.grid.near_lip(n)
                            || t.world.grid.near_fall(n)
                    })
                });
                let wants_anti_preaim = !wants_crouch
                    && is_held_shooter
                    && (12.0..=45.0).contains(&dist)
                    && !is_bolt
                    && self.reload_under_way(now).is_none()
                    && !on_tight_ledge;
                let sees_crouched = if wants_crouch || wants_anti_preaim {
                    let aim_at = view
                        .and_then(|v| v.place(track.who()))
                        .filter(|p| p.alive)
                        .map_or_else(|| track.at() + Vec3::new(0.0, CHEST, 0.0), PlaceView::chest);
                    let crouched_eye = still_eye(me.feet, true);
                    let clear = tactics
                        .map(|t| t.sees(crouched_eye, aim_at))
                        .unwrap_or_else(|| self.aim.sight.line_clear(crouched_eye, aim_at));
                    if !clear && wants_crouch {
                        log::trace!(
                            "reflex: crouch_fire vetoed for target {} (crouched eye blocked)",
                            track.who()
                        );
                    }
                    clear
                } else {
                    false
                };
                self.footwork.crouch_fire = wants_crouch && sees_crouched;
                self.footwork.anti_preaim_until = if wants_anti_preaim && sees_crouched {
                    let peek_ms = anti_preaim_duration_ms(me.place, track.who(), now);
                    log::debug!(
                        "reflex: bot {} anti-pre-aim crouch-peek ({peek_ms} ms) on held-line shooter {} at {:.1} m",
                        me.place,
                        track.who(),
                        dist
                    );
                    Some(now.saturating_add(peek_ms))
                } else {
                    None
                };
                // (No draw for a sure one: the bots' random sequence stays
                // as it was for an automatic weapon.)
                let strafe = c.fire.strafe_chance(gun);
                self.footwork.strafe_fire = strafe >= 1.0 || rng.unit() < strafe;
                // Play 19: a new enemy is spotted once in the crosshair.
                let lately = self
                    .spotting.spotted
                    .iter()
                    .any(|(who, at)| *who == track.who() && *at + c.spot_again_ms > now);
                self.spotting.spot_pending = (!lately && rng.unit() < c.spot_chance).then_some(track.who());
            }
            Some(_) => {}
            None => {
                self.lose_target(now);
                // Play 6: a shot heard lately, nothing seen: turn to it.
                // A shot (`player_bots_behaviour.md` §3 play 6), not a
                // step or a reload: one of the sounds of him it heard was
                // a shot (with no view, any sound).
                let fired = |who: Place| {
                    view.is_none_or(|view| {
                        view.sounds.iter().any(|sound| {
                            sound.from == who
                                && sound.kind == SoundKind::Shot
                                && sound.time + 1_500 >= now
                        })
                    })
                };
                let heard = memory
                    .tracks()
                    .iter()
                    .filter(|t| t.source == Source::Heard && t.time + 1_500 >= now && fired(t.who))
                    .min_by(|a, b| {
                        a.at.distance_xz(me.feet)
                            .total_cmp(&b.at.distance_xz(me.feet))
                    });
                // A look of `sound_ms`, again after `sound_again_ms`: heard
                // tracks now last (no callout wipes them), and a bot
                // turning at every think to every shot stopped doing
                // anything else.
                if let Some(track) = heard
                    && now >= self.looks.next_sound
                {
                    self.looks.sound = Some((track.at, now + c.sound_ms));
                    self.looks.next_sound = now + c.sound_ms + c.sound_again_ms;
                }
            }
        }
    }

    /// The threat to turn to at this think (`CombatTuning::threat_*`): hit,
    /// the nearest enemy it sensed firing lately unless that is the target
    /// it sees; not hit, a shot heard near from outside its view and nearer
    /// than its target. By its own senses only: a shot sound of an enemy
    /// it sees now, or whose place it heard (a heard track as new as the
    /// shot window).
    pub(super) fn threats(
        &mut self,
        me: &PlaceView,
        view: &MatchView,
        memory: &Memory,
        now: u32,
        hit: bool,
        c: &CombatTuning,
    ) {
        if self.looks.threat.is_some_and(|t| now >= t.until) {
            self.looks.threat = None;
        }
        if !hit && (self.looks.threat.is_some() || now < self.looks.next_threat) {
            return;
        }
        let mut shooters: Vec<Sensed> = Vec::new();
        for sound in view.sounds.iter() {
            if sound.kind != SoundKind::Shot
                || sound.time + c.threat_shot_ms < now
                || shooters.iter().any(|s| s.0 == sound.from)
            {
                continue;
            }
            let known = match memory.seen(sound.from, now, view.clock) {
                Some(seen) => Some((seen.at(), 0.0, true)),
                None => memory
                    .tracks()
                    .iter()
                    .find(|t| {
                        t.who == sound.from
                            && t.source == Source::Heard
                            && t.time + c.threat_shot_ms >= now
                    })
                    .map(|t| (t.at, t.error_m, false)),
            };
            if let Some((at, error_m, seen)) = known {
                shooters.push((sound.from, at, error_m, seen));
            }
        }
        let d = |at: Vec3| at.distance_xz(me.feet);
        // [FT1] Hit: who hit it is the nearest it sensed firing, the target it sees as well (a man sees who shoots at him).
        if hit {
            self.hits.hit_by = shooters
                .iter()
                .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
                .map(|s| HitBy { who: s.0, at: now, from: s.1, at_m: (s.1 - me.feet).length(), share: None })
                .or(self.hits.hit_by);
        }
        let target_at = self
            .engage.target
            .and_then(|target| memory.seen(target, now, view.clock))
            .map(|t| t.at());
        let pick = if hit {
            shooters
                .iter()
                .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
                .filter(|s| !(Some(s.0) == self.engage.target && s.3))
        } else {
            shooters
                .iter()
                .filter(|s| {
                    !s.3 && d(s.1) <= c.threat_heard_m
                        && !super::super::sense::in_view(me.feet, me.yaw, s.1, c.threat_off_deg * 2.0)
                        && target_at.is_none_or(|at| d(s.1) < d(at))
                })
                .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
        };
        if let Some(&(_, at, error_m, _)) = pick {
            if hit {
                self.hits.last_hit = Some(super::super::concede::Hit { shooter_at: at, from: me.feet, at: now });
                super::super::concede::tally(me.side, super::super::concede::Tally::LoneHit);
            }
            self.looks.threat = Some(Threat {
                at,
                error_m,
                until: now + c.threat_ms,
                hit,
                bearing: None,
            });
            self.looks.next_threat = now + c.threat_ms + c.threat_again_ms;
            return;
        }
        if hit {
            use hit_marks::Mark;
            let hands_full = me.carried.hands_full();
            if shooters.is_empty() {
                hit_marks::add(me.side, Mark::Unsensed);
                if hands_full {
                    hit_marks::add(me.side, Mark::UnsensedCarrying);
                }
            }
            return;
        }
        // Not hit: a step or a reload heard near from outside the view.
        let heard = memory
            .tracks()
            .iter()
            .filter(|t| {
                t.source == Source::Heard
                    && t.time + c.threat_shot_ms >= now
                    && d(t.at) <= c.glance_heard_m
                    && !super::super::sense::in_view(me.feet, me.yaw, t.at, c.threat_off_deg * 2.0)
                    && target_at.is_none_or(|at| d(t.at) < d(at) * c.glance_heard_share)
            })
            .min_by(|a, b| d(a.at).total_cmp(&d(b.at)));
        if let Some(track) = heard {
            self.looks.threat = Some(Threat {
                at: track.at,
                error_m: track.error_m,
                until: now + c.glance_ms,
                hit: false,
                bearing: None,
            });
            self.looks.next_threat = now + c.glance_ms + c.threat_again_ms;
        }
    }

    /// No target: a glance at a teammate's "shot from there" callout along its direction, outside the view.
    pub(super) fn glances(&mut self, look: ThinkView<'_, '_>, c: &CombatTuning) {
        let ThinkView { me, sit, now, .. } = look;
        if self.looks.glance.is_some_and(|(_, until)| now >= until) {
            self.looks.glance = None;
        }
        if self.engage.target.is_some()
            || self.looks.glance.is_some()
            || self.looks.threat.is_some_and(|t| now < t.until)
            || self.looks.sound.is_some_and(|(_, until)| now < until)
            || now < self.looks.next_told
        {
            return;
        }
        let d = |at: Vec3| at.distance_xz(me.feet);
        let outside =
            |at: Vec3| !super::super::sense::in_view(me.feet, me.yaw, at, c.threat_off_deg * 2.0);
        // A teammate hit from a direction near by: along it, once.
        let weighed = self.looks.told_until;
        let shot_from = sit
            .team
            .into_iter()
            .flat_map(|team| team.shots_told(me.place, me.feet, now))
            .filter(|s| {
                s.time > weighed
                    && s.time + c.glance_told_fresh_ms >= now
                    && d(s.at) <= c.hit_told_m
            })
            .max_by_key(|s| s.time);
        if let Some(shot) = shot_from {
            self.looks.told_until = shot.time;
            let at = step_along(shot.at, shot.bearing, c.hit_look_m);
            if outside(at) {
                self.looks.glance = Some((at, now + c.glance_ms));
                self.looks.next_told = now + c.glance_told_every_ms;
                hit_marks::add(me.side, hit_marks::Mark::CalloutGlance);
            }
        }
    }

    /// [smoke] A glance at `at` (a cloud's edge, on its floor) until `until`, if nothing else holds the look: no
    /// target nor one lost within [`LOST_MS`] (the pre-aim at where he went), no glance, trade watch, threat or sound
    /// under way. Whether it was taken.
    pub(crate) fn watch_smoke(&mut self, at: Vec3, now: u32, until: u32) -> bool {
        let busy = self.engage.target.is_some()
            || self.engage.lost.is_some_and(|(_, lost)| now <= lost + LOST_MS)
            || self.looks.glance.is_some_and(|(_, end)| now < end)
            || self.looks.trade.is_some_and(|(_, end)| now < end)
            || self.looks.threat.is_some_and(|t| now < t.until)
            || self.looks.sound.is_some_and(|(_, end)| now < end);
        if !busy {
            self.looks.glance = Some((at, until));
        }
        !busy
    }

    /// Play 21: the partner died at a spot lately: watch it.
    pub(super) fn trade_watch(&mut self, sit: &Situation, now: u32, c: &CombatTuning) {
        if self.looks.trade.is_some_and(|(_, until)| now >= until) {
            self.looks.trade = None;
        }
        let (Some(team), Some(partner)) = (sit.team, sit.partner) else {
            return;
        };
        if let Some(spot) = team
            .danger_within(now, c.trade_ms)
            .filter(|spot| spot.victim == partner)
            .max_by_key(|spot| spot.time)
        {
            self.looks.trade = Some((spot.at, spot.time + c.trade_ms));
        }
    }

    /// What the senses showed of the enemies' habits: who holds an angle
    /// (seen crouched, aiming, still) and who stays at one place.
    pub(super) fn watch_enemies(&mut self, view: &MatchView, memory: &Memory, now: u32, c: &CombatTuning) {
        for track in memory.all_seen(now, view.clock) {
            let Some(body) = view.place(track.who()) else {
                continue;
            };
            if body.crouched() && body.keys & key::AIM != 0 && body.speed() <= c.held_speed {
                self.looks.held.retain(|(who, _, _)| *who != track.who());
                self.looks.held.push((track.who(), track.at(), now));
            }
        }
        self.looks.held.retain(|(_, _, at)| *at + c.held_memory_ms >= now);
        for track in memory.tracks() {
            if !matches!(track.source, Source::Seen | Source::Heard) || track.time + 500 < now {
                continue;
            }
            match self.looks.camps.iter_mut().find(|camp| camp.who == track.who) {
                Some(camp) if camp.at.distance_xz(track.at) <= c.camp_m + track.error_m => {
                    camp.last = camp.last.max(track.time);
                }
                Some(camp) => {
                    *camp = Camp {
                        who: track.who,
                        at: track.at,
                        since: track.time,
                        last: track.time,
                    };
                }
                None => self.looks.camps.push(Camp {
                    who: track.who,
                    at: track.at,
                    since: track.time,
                    last: track.time,
                }),
            }
        }
        self.looks.camps
            .retain(|camp| camp.last + c.held_memory_ms >= now);
    }
}
