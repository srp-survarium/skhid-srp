//! When the reflex takes the legs to go at an enemy or step aside: the punish of a reload, the push on a hurt one, the side steps.

use mapdata::Vec3;

use crate::v026g::drive::key;
use super::super::know::Source;
use super::super::rng::Rng;
use super::super::tuning::CombatTuning;
use super::super::view::{Place, SoundKind};
use super::{Reflex, ThinkView};
use super::cover::Cover;

/// Paired urgency finish pressure bounds (when global `worth.push_m` is `0.0`).
const PAIRED_FINISH_BEHIND_LATE: f32 = 0.4;
const PAIRED_FINISH_MATE_M: f32 = 20.0;
const PAIRED_FINISH_PUSH_M: f32 = 18.0;
const PAIRED_FINISH_PUSH_MS: u32 = 4_000;
/// Missing health share (`Wounds::hurt`) corresponding to estimated remaining `health <= 0.55`.
const PAIRED_FINISH_HURT: f32 = 0.45;
const PAIRED_FINISH_HELD_KILLS: usize = 2;
const PAIRED_FINISH_HELD_NEAR_M: f32 = 8.0;

/// Why the reflex takes the legs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LegsWhy {
    /// Play 5: at a reloading enemy.
    Punish,
    /// Play 7: out of his sight.
    BreakSight,
    /// Play 7: back from another angle.
    RePeek,
    /// Play 11: into the weapon's band.
    Range,
    /// Play 20: in after the grenade.
    AfterGrenade,
    /// Play 20: standing still from the press to the launch, for the throw
    /// leaves from where the thrower is then.
    Throwing,
    /// Play 20: bounded lateral step-out out of cover before throwing a frag.
    ThrowStep,
    /// A smoke throw: standing still from the turn to the launch, as [`Self::Throwing`]; with `smoke.throw_keeps_route`
    /// the route stays for the walk on after it.
    ThrowingSmoke,
    /// [A208 `smoke.wait_for_cloud`] Holding short of a crossing until a cloud hides it (`smoke::CloudWait`): the
    /// route stays for the walk on.
    WaitingForCloud,
    /// [pincer] Holding at a pincer's stage for the teammate coming in on the other bearing (`lane_draw::pincer`).
    PincerHold,
    /// A hurt enemy who broke sight: on his last place while he cannot mend
    /// ([`Reflex::finish`]); the push is this state, the enemy is its own.
    Finish(Place),
    /// Aimed in and firing: standing on its feet with the side step only ([`Gait::StandStrafe`]).
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests make it now: its switch is gone"))]
    Stand,
}

/// [`CombatTuning::gate_from_client`] A jump key held this long is one press (the drive holds a jump `JUMP_HOLD_MS`).
pub(super) const JUMP_PRESS_MS: u32 = 500;

/// The legs as the reflex wants them this tick, instead of the play's go,
/// pace and stance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Legs {
    pub(crate) at: Vec3,
    pub(crate) within_m: f32,
    /// Sprint where the way allows (firing still stops the sprint).
    pub(crate) run: bool,
    pub(crate) crouch: bool,
    pub(crate) why: LegsWhy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Push {
    pub(super) toward: Vec3,
    pub(super) from: u32,
    pub(super) until: u32,
    pub(super) run: bool,
    pub(super) why: LegsWhy,
}

pub(super) fn step_toward(from: Vec3, to: Vec3, m: f32) -> Vec3 {
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let d = dx.hypot(dz).max(1e-3);
    Vec3::new(from.x + dx / d * m, from.y, from.z + dz / d * m)
}

impl Reflex {
    /// [measure] Whether the legs are in the push after a grenade at `now`.
    #[cfg(test)]
    pub(crate) fn after_grenade(&self, now: u32) -> bool {
        self.maneuver.push
            .is_some_and(|p| p.why == LegsWhy::AfterGrenade && p.from <= now && now < p.until)
    }

    /// The hurt enemy it pushes on now and until when: the team's cap counts this bot while it does
    /// (`Wounds::push_claim`), and not after (`Wounds::push_release`).
    pub(crate) fn pushing(&self) -> Option<(Place, u32)> {
        match self.maneuver.push {
            Some(Push { why: LegsWhy::Finish(victim), until, .. }) => Some((victim, until)),
            _ => None,
        }
    }

    /// Play 5 + fair audio/visual vulnerability rush (`SoundKind::Reload | Switch | PinPull | Use` and
    /// `TeamKnowledge::vulnerable` cues): at a vulnerable enemy within fair audible/visual range,
    /// sprinting beyond `8 m` and never into a `kills >= 2` `HeldLine`.
    pub(super) fn punish(&mut self, look: ThinkView<'_, '_>, c: &CombatTuning, rng: &mut Rng) {
        use super::super::know::{VULN_HEARD_MAX_M, VULN_SEEN_MAX_M, VulnerableKind};
        let ThinkView { me, sit, memory, now } = look;
        const PUNISH_HEALTH_MIN: f32 = 0.45;
        const PUNISH_HELD_NEAR_M: f32 = 8.0;
        const PUNISH_HELD_KILLS: usize = 2;

        let in_duel = now < self.maneuver.duel_until;
        let can_rush_off_duel = !in_duel
            && !self.dry()
            && me.health >= PUNISH_HEALTH_MIN
            && !sit.view.objective().keeps_way(me)
            && self.maneuver.push.is_none_or(|p| now >= p.until);
        let dangerous_held = |who: Place, at: Vec3| {
            sit.team.is_some_and(|team| {
                team.orders.threat.held.iter().any(|l| {
                    l.kills >= PUNISH_HELD_KILLS
                        && (l.shooter == who
                            || l.covers(at)
                            || l.at.distance_xz(at) <= PUNISH_HELD_NEAR_M)
                })
            })
        };

        let view = sit.view;
        let weighed = self.maneuver.punished_until;
        for sound in &view.sounds {
            let vuln_kind = match sound.kind {
                SoundKind::Reload => Some(VulnerableKind::Reload),
                SoundKind::Switch => Some(VulnerableKind::Switch),
                SoundKind::PinPull => Some(VulnerableKind::PinPull),
                SoundKind::Use => Some(VulnerableKind::Use),
                _ => None,
            };
            let Some(kind) = vuln_kind else {
                continue;
            };
            if sound.time <= weighed {
                continue;
            }
            self.maneuver.punished_until = self.maneuver.punished_until.max(sound.time);
            let window_ms = if in_duel {
                match kind {
                    VulnerableKind::Reload | VulnerableKind::Switch => c.punish_window_ms,
                    VulnerableKind::PinPull | VulnerableKind::Use => {
                        c.punish_window_ms.max(kind.window_ms())
                    }
                }
            } else {
                kind.window_ms()
            };
            if sound.time + window_ms < now {
                continue;
            }
            if !in_duel && !can_rush_off_duel {
                continue;
            }
            let Some(enemy) = view.place(sound.from) else {
                continue;
            };
            if !view.is_foe(me.side, enemy) || !enemy.alive {
                continue;
            }
            let Some(track) = memory.tracks().iter().find(|t| t.who == sound.from) else {
                continue;
            };
            if !track.source.own() || now.saturating_sub(track.time) > super::super::worth::SENSED_WITHIN_MS {
                continue;
            }
            let d = sound.at.distance_xz(me.feet);
            let d3 = (sound.at - me.feet).length();
            let seen_limit = if in_duel { c.punish_m } else { VULN_SEEN_MAX_M };
            let seen = memory.seen(sound.from, now, view.clock).is_some() && d <= seen_limit;
            let heard_cull = match sound.kind {
                SoundKind::Use => c.punish_heard_m.min(VULN_HEARD_MAX_M),
                _ => c.punish_heard_m.min(super::super::sense::RELOAD_CULL_M),
            };
            let heard = track.source == Source::Heard
                && track.time + 300 >= sound.time
                && d3 <= heard_cull;
            let push_at = track.own.map_or(track.at, |(at, _)| at);
            if !in_duel && push_at.distance_xz(me.feet) > VULN_SEEN_MAX_M {
                continue;
            }
            if (!in_duel || d > super::super::sense::RELOAD_CULL_M) && dangerous_held(sound.from, push_at) {
                continue;
            }
            let chance_ok = if in_duel {
                rng.unit() < c.punish_chance
            } else {
                true
            };
            if (seen || heard)
                && sit.tactics.is_none_or(|t| t.fine_goal(push_at, now, sit.side))
                && chance_ok
            {
                self.maneuver.push = Some(Push {
                    toward: push_at,
                    from: now,
                    until: now + c.punish_ms,
                    run: !in_duel,
                    why: LegsWhy::Punish,
                });
                // Out of cover at once: the window is now.
                self.maneuver.cover = Cover::Open;
                return;
            }
        }
        // Fair teammate callout vulnerability cues (`TeamKnowledge::vulnerable`, ready after `callout_ms`).
        if (in_duel || can_rush_off_duel)
            && self.maneuver.push.is_none_or(|p| now >= p.until)
            && let Some(team) = sit.team
            && let Some(cue) = team.nearest_vulnerable(me.feet, now, VULN_SEEN_MAX_M)
            && view.place(cue.who).is_some_and(|e| view.is_foe(me.side, e) && e.alive)
            && let Some(track) = memory.tracks().iter().find(|t| {
                t.who == cue.who
                    && t.source.own()
                    && now.saturating_sub(t.time) <= super::super::worth::SENSED_WITHIN_MS
            })
        {
            let push_at = track.own.map_or(track.at, |(at, _)| at);
            if push_at.distance_xz(me.feet) <= VULN_SEEN_MAX_M
                && !dangerous_held(cue.who, push_at)
                && sit.tactics.is_none_or(|t| t.fine_goal(push_at, now, sit.side))
            {
                self.maneuver.push = Some(Push {
                    toward: push_at,
                    from: now,
                    until: cue.until.min(now + c.punish_ms),
                    run: !in_duel,
                    why: LegsWhy::Punish,
                });
                self.maneuver.cover = Cover::Open;
            }
        }
    }

    /// R2: a hurt enemy this bot fired at has broken sight within `push_m`: it goes on his last place
    /// while his pain cannot have mended (`push_ms` from the hit, the pain refills from 8 s), one bot
    /// of the team or two (`push_bots`, the team's claim), the others hold their angles. By what the team
    /// saw land ([`super::super::worth::Wounds`]), never the enemy's pools. Not a carrier, not a bot that sees
    /// an enemy, not one hiding or already pushing; a seen enemy ends it (the fight is the reflex's).
    ///
    /// When global `worth.push_m <= 0.0`, paired urgency finish pressure still allows a bounded finish
    /// (`18 m`, `4_000 ms`) when `behind_late >= 0.4` or `in_push_commit`, a living teammate is within
    /// `20 m`, the team can respawn, the target is wounded (`health <= 0.55` via fair `Wounds`), and
    /// the target is not inside a proven `HeldLine` (`kills >= 2`).
    pub(super) fn finish(&mut self, look: ThinkView<'_, '_>, c: &CombatTuning) {
        let ThinkView { me, sit, memory, now } = look;
        let w = &c.worth;
        // The push is the legs' state ([`LegsWhy::Finish`]): it ends with its time, or with a target.
        if let Some((victim, until)) = self.pushing()
            && (now >= until || self.engage.target.is_some())
        {
            if now >= until {
                self.worth.worth_stats.push_expired += 1;
            } else if self.engage.target == Some(victim) {
                self.worth.worth_stats.push_seen_again += 1;
            } else {
                self.worth.worth_stats.push_other_target += 1;
            }
            self.maneuver.push = None;
        }
        if self.maneuver.push.is_some_and(|p| now < p.until)
            || self.engage.target.is_some()
            || !matches!(self.maneuver.cover, Cover::Open)
            || sit.view.objective().keeps_way(me)
            || self.dry()
        {
            return;
        }
        let can_respawn = sit.view.objective().may_respawn(sit.view, me.side);
        let urgent = sit.tempo.behind_late >= PAIRED_FINISH_BEHIND_LATE || sit.tempo.in_push_commit;
        let mate_near = sit
            .view
            .mates_of(me.scope())
            .any(|p| p.place != me.place && p.feet.distance_xz(me.feet) <= PAIRED_FINISH_MATE_M);
        if !(can_respawn && urgent && mate_near) {
            return;
        }
        let (push_m, push_ms, push_hurt) =
            (PAIRED_FINISH_PUSH_M, PAIRED_FINISH_PUSH_MS, PAIRED_FINISH_HURT);
        let (Some(team), Some((victim, fired))) = (sit.team, self.shots.last_fired) else {
            return;
        };
        let Some(enemy) = sit.view.place(victim).filter(|p| p.alive && sit.view.is_foe(me.side, p)) else {
            return;
        };
        let Some(last_hit) = team.enemies.wounds.last_hit(victim, enemy.spawned, now, me.place, w.told_ms) else {
            return;
        };
        if now >= last_hit.saturating_add(push_ms)
            || fired.abs_diff(last_hit) > w.credit_ms
            || team.enemies.wounds.hurt(victim, enemy.spawned, now, me.place, w.told_ms) < push_hurt
            || !team.enemies.wounds.may_push(victim, me.place, now, w.push_bots)
            || !memory.all_seen(now, sit.view.clock).is_empty()
        {
            return;
        }
        // By the team's own senses (seen, heard, told; never a cheat's place) within the fairness bound.
        let Some(track) = memory.tracks().iter().find(|t| {
            t.who == victim
                && t.source.own()
                && now.saturating_sub(t.time) <= super::super::worth::SENSED_WITHIN_MS
        }) else {
            return;
        };
        super::super::fairness::read(me.side, super::super::fairness::Site::Push, track, now);
        let at = track.own.map_or(track.at, |(at, _)| at);
        if at.distance_xz(me.feet) > push_m {
            return;
        }
        if team.orders.threat.held.iter().any(|l| {
            l.kills >= PAIRED_FINISH_HELD_KILLS
                && (l.shooter == victim
                    || l.covers(at)
                    || l.at.distance_xz(at) <= PAIRED_FINISH_HELD_NEAR_M)
        }) {
            return;
        }
        if sit.tactics.is_some_and(|t| !t.fine_goal(at, now, sit.side)) {
            log::trace!("reflex: finish push skipped — target not fine_goal");
            return;
        }
        let until = last_hit + push_ms;
        self.maneuver.push = Some(Push {
            toward: at,
            from: now,
            until,
            run: false,
            why: LegsWhy::Finish(victim),
        });
        self.worth.worth_stats.pushes += 1;
        self.notes.debug_notes.push(format!(
            "paired urgency finish push on wounded enemy {victim} ({:.1} m, behind_late={:.2}, commit={})",
            at.distance_xz(me.feet),
            sit.tempo.behind_late,
            sit.tempo.in_push_commit,
        ));
        self.worth.worth_notes.push(format!("pushes on hurt enemy {victim}"));
    }

    /// A run of the side step the other way than the last.
    pub(super) fn step_aside(&mut self, now: u32, c: &CombatTuning, rng: &mut Rng) {
        let next = match self.footwork.strafe_last {
            key::LEFT => key::RIGHT,
            key::RIGHT => key::LEFT,
            _ if rng.unit() < 0.5 => key::LEFT,
            _ => key::RIGHT,
        };
        self.footwork.strafe = next;
        self.footwork.strafe_last = next;
        self.footwork.strafe_until =
            now + rng.range(c.strafe_run_ms.0 as f32, c.strafe_run_ms.1 as f32) as u32;
    }

    /// The side step this tick while it stands to aim: runs one way then
    /// the other, now and then a still moment between.
    pub(super) fn side_step(&mut self, now: u32, c: &CombatTuning, rng: &mut Rng) -> u32 {
        if now >= self.footwork.strafe_until {
            if self.footwork.strafe != 0 && rng.unit() < c.strafe_still_chance {
                self.footwork.strafe = 0;
                self.footwork.strafe_until =
                    now + rng.range(c.strafe_still_ms.0 as f32, c.strafe_still_ms.1 as f32) as u32;
            } else {
                self.step_aside(now, c, rng);
            }
        }
        self.footwork.strafe
    }

    /// The legs the reflex takes this tick, if any.
    pub(super) fn legs(&mut self, me_feet: Vec3, now: u32) -> Option<Legs> {
        if self.maneuver.push.is_some_and(|p| now >= p.until) {
            self.maneuver.push = None;
        }
        match self.maneuver.cover {
            Cover::Hiding { at, arrived, .. } => {
                return Some(Legs {
                    at,
                    within_m: if arrived.is_some() { 1.2 } else { 0.8 },
                    run: arrived.is_none(),
                    crouch: false,
                    why: LegsWhy::BreakSight,
                });
            }
            Cover::Peeking { at, .. } => {
                return Some(Legs {
                    at,
                    within_m: 0.8,
                    run: false,
                    crouch: false,
                    why: LegsWhy::RePeek,
                });
            }
            Cover::Open => {}
        }
        if let Some(push) = self.maneuver.push.filter(|p| now >= p.from) {
            return Some(Legs {
                at: push.toward,
                within_m: 3.0,
                run: push.run && push.toward.distance_xz(me_feet) > 8.0,
                crouch: false,
                why: push.why,
            });
        }
        let at = self.outrange.range_step.filter(|_| self.engage.target.is_some())?;
        Some(Legs {
            at,
            within_m: 1.0,
            run: false,
            crouch: false,
            why: LegsWhy::Range,
        })
    }
}
